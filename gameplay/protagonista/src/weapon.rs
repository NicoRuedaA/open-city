//! Prueba de destrucción (Nico, 2026-12-19): apuntar y disparar en tercera
//! persona con un lanzamisiles provisional —cilindro en el hombro y esfera
//! de munición— para probar la destrucción estructural existente.
//!
//! Controles a pie: clic derecho mantenido (o tecla R) apuntar con mira,
//! clic izquierdo disparar. La explosión emite [`Explosion`]; `city_app`
//! la convierte en daño a nodos estructurales (`WorldDelta`), con colapso
//! por DAG, escombros, NavMesh regenerada y testigos como ya estaba previsto.
//!
//! FX de la explosión (Nico, 2026-12-20): fogonazo breve, fuego y humo que
//! se disipan en ~2 s, onda de polvo por el suelo, chispas y marca de
//! quemado. Nada de esfera naranja gigante tapando la escena.
//!
//! Depuración declarada: `OC_WEAPON_DEMO=1` apunta a una fachada fija de la
//! plaza, dispara una sola vez a los 5 s y registra el coste de fotograma
//! de la explosión/colapso (con `OC_NO_VSYNC=1` sale al terminar de medir).
//! Sirve para las capturas de secuencia con `OC_SCREENSHOT`/`OC_SHOT_FRAME`.
//! `OC_WEAPON_DEMO="x,y,z;apunta;dispara"` elige el blanco y los segundos.
//!
//! Agarres por arma (Nico, 2026-12-20): teclas 1/2/3/4 cambian entre
//! lanzamisiles al hombro, rifle a dos manos, pistola a dos manos y
//! francotirador con mira (5 deja las manos vacías). Las
//! armas son modelos de Quaternius con licencia CC0 (`assets/quaternius/`,
//! procedencia y hashes en su manifiesto; el lanzamisiles va recoloreado
//! a verde oliva y con empuñadura delantera procedural). El misil en
//! vuelo —cuerpo, ojiva, aletas, llama y estela de humo— es procedural
//! propio, igual que el fogonazo de boca de rifle y pistola. Los brazos
//! se resuelven con IK de dos
//! huesos sobre el esqueleto Rocketbox del jugador (tras la animación,
//! antes de propagar transformaciones) y los dedos con poses de curl
//! propias por tipo de agarre —sin assets externos: se evaluó Handcraft
//! (MIT) pero no se incorporó ningún archivo suyo—. `OC_WEAPON=<kind>` fija
//! el arma inicial y `OC_GRIP_DEMO=<kind>` fuerza el apuntado para capturas.

use crate::player::{CameraMode, Driving, MainCamera, Notice, PlayerVisualRoot};
use avian3d::prelude::*;
use bevy::app::AnimationSystems;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use city_feel::FloatSpring;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};
use crate::persons::Pedestrian;
use crate::people::PlayerHurt;
use crate::persons::RocketboxPed;
use crate::bullet_marks::Impact;
use city_render::decal::NoMarks;
use city_render::destruction::{Puff, Scorch, Shockwave};
use std::collections::HashMap;

/// Fachada objetivo de la demo de capturas (frente oeste de la plaza, desde
/// el arranque del jugador). Solo se usa con `OC_WEAPON_DEMO`.
const DEMO_TARGET: Vec3 = Vec3::new(364.3, 2.3, 237.5);

fn demo_enabled() -> bool {
    demo().is_some()
}

/// Blanco de la demo y segundos en los que apunta y dispara.
fn demo() -> Option<(Vec3, f32, f32)> {
    static DEMO: std::sync::OnceLock<Option<(Vec3, f32, f32)>> = std::sync::OnceLock::new();
    *DEMO.get_or_init(|| std::env::var("OC_WEAPON_DEMO").ok().map(|v| parse_demo(&v)))
}

fn parse_demo(spec: &str) -> (Vec3, f32, f32) {
    let n: Vec<f32> = spec.split([',', ';']).filter_map(|x| x.trim().parse().ok()).collect();
    match n[..] {
        [x, y, z, aim_s, fire_s] => (Vec3::new(x, y, z), aim_s, fire_s),
        _ => (DEMO_TARGET, 4.0, 5.0),
    }
}

/// Hombro derecho de quien está de pie, visto desde sus pies (m): las armas
/// están colocadas respecto a él.
const SHOULDER: Vec3 = Vec3::new(0.18, 1.38, 0.02);

/// Tipo de arma de prueba: cada una con su agarre (posiciones de manos,
/// orientación de la mano y curl de dedos) y su balística provisional.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponKind {
    Launcher,
    Rifle,
    Pistol,
    Sniper,
}

impl WeaponKind {
    pub fn from_name(v: &str) -> Option<Self> {
        match v {
            "launcher" | "lanzamisiles" => Some(Self::Launcher),
            "rifle" => Some(Self::Rifle),
            "pistol" | "pistola" => Some(Self::Pistol),
            "sniper" | "francotirador" => Some(Self::Sniper),
            _ => None,
        }
    }
    /// Nombre corto para HUD y guardado.
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Launcher => "Lanzamisiles",
            Self::Rifle => "Rifle",
            Self::Pistol => "Pistola",
            Self::Sniper => "Francotirador",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Launcher => "launcher",
            Self::Rifle => "rifle",
            Self::Pistol => "pistol",
            Self::Sniper => "sniper",
        }
    }
    pub fn index(self) -> usize {
        match self {
            Self::Launcher => 0,
            Self::Rifle => 1,
            Self::Pistol => 2,
            Self::Sniper => 3,
        }
    }
    /// Balas por cargador.
    pub fn magazine(self) -> u32 {
        match self {
            Self::Launcher => 1,
            Self::Rifle => 30,
            Self::Pistol => 12,
            Self::Sniper => 5,
        }
    }
    /// Tiempo de recarga (s).
    pub fn reload_s(self) -> f32 {
        match self {
            Self::Launcher => 1.6,
            Self::Rifle => 1.4,
            Self::Pistol => 1.0,
            Self::Sniper => 2.2,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Launcher => "Lanzamisiles (1)",
            Self::Rifle => "Rifle (2)",
            Self::Pistol => "Pistola (3)",
            Self::Sniper => "Francotirador (4)",
        }
    }
    /// Reglas puras de la mira: solo el francotirador lleva visor.
    pub fn scope_spec(self) -> Option<city_feel::ScopeSpec> {
        match self {
            Self::Sniper => Some(city_feel::ScopeSpec::default()),
            _ => None,
        }
    }
    /// (posición al apuntar, posición de transporte, rotación de
    /// transporte) en el espacio de la raíz visual del jugador (pies
    /// en el origen, frente −Z, derecha +X) con el hombro en [`SHOULDER`].
    /// El lanzamisiles va siempre encima del hombro, con la boca algo
    /// levantada al llevarlo; el rifle, cruzado por delante del cuerpo, y al
    /// apuntar, con la culata sobre el hombro; la pistola, con la boca baja.
    /// Al apuntar la rotación es `Rx(pitch)` de la cámara y se interpola
    /// (slerp) desde la de transporte. Lo que va por delante se aparta
    /// `paunch` (m) de barriga de más. Las medidas salen de
    /// `npcs/fabrica/choques.py`, que dice cuánto se mete cada una en el cuerpo.
    fn pose(self, paunch: f32) -> (Vec3, Vec3, Quat) {
        let belly = Vec3::Z * paunch;
        match self {
            Self::Launcher => (
                Vec3::new(0.265, 1.535, -0.305),
                Vec3::new(0.285, 1.63, -0.27),
                Quat::from_rotation_x(0.3),
            ),
            Self::Rifle | Self::Sniper => (
                Vec3::new(0.24, 1.54, -0.34),
                Vec3::new(0.09, 1.264, -0.22) - belly * 1.3,
                Quat::from_euler(EulerRot::YXZ, 1.05, -0.3, 0.0),
            ),
            Self::Pistol => (
                Vec3::new(0.04, 1.34, -0.37) - belly * 0.6,
                Vec3::new(0.10, 1.14, -0.28) - belly * 1.5,
                Quat::from_rotation_x(-0.62),
            ),
        }
    }
    /// Posición al apuntar con la cámara inclinada `pitch`. Las armas largas
    /// giran sobre el hombro en que se apoyan: si girasen sobre la mano, la
    /// parte de atrás se clavaría en la cabeza o en la espalda.
    fn aimed(self, paunch: f32, pitch: f32) -> Vec3 {
        let (aim, ..) = self.pose(paunch);
        if self == Self::Pistol {
            return aim;
        }
        let rest = SHOULDER + Vec3::new(0.04, 0.09, 0.0);
        rest + Quat::from_rotation_x(pitch) * (aim - rest)
    }
    /// Puntos de agarre locales al arma: [mano derecha, mano izquierda].
    fn grips(self) -> [Vec3; 2] {
        match self {
            Self::Launcher => [Vec3::new(0.0, -0.125, 0.0), Vec3::new(0.0, -0.125, -0.17)],
            Self::Rifle | Self::Sniper => [Vec3::new(0.0, -0.10, 0.02), Vec3::new(0.0, -0.05, -0.20)],
            Self::Pistol => [Vec3::new(0.0, -0.06, 0.02), Vec3::new(-0.035, -0.08, 0.015)],
        }
    }
    /// Dirección muñeca→nudillos deseada por mano, local al arma: los
    /// dedos cruzan bajo el tubo/guardamanos y apuntan al frente en la
    /// empuñadura de rifle y pistola.
    fn hand_dirs(self) -> [Vec3; 2] {
        match self {
            Self::Launcher => [Vec3::new(0.0, 0.2, -1.0), Vec3::new(0.0, 0.2, -1.0)],
            Self::Rifle | Self::Sniper => [Vec3::new(0.0, 0.2, -1.0), Vec3::new(1.0, 0.1, -0.2)],
            Self::Pistol => [Vec3::new(0.0, 0.15, -1.0), Vec3::new(0.7, 0.0, -0.5)],
        }
    }
    /// Hacia dónde queda el índice respecto al meñique, local al arma: con
    /// [`Self::hand_dirs`] fija la mano entera y no gira sobre la empuñadura.
    fn hand_ups(self) -> [Vec3; 2] {
        match self {
            Self::Rifle | Self::Sniper => [Vec3::Y, Vec3::new(0.1, 0.25, -1.0)],
            _ => [Vec3::Y; 2],
        }
    }
    /// Sitio y giro al correr, como [`Self::pose`]. El rifle se recoge contra
    /// el pecho con la boca hacia arriba; la pistola va en la mano, que
    /// bracea suelta ([`carried`]).
    fn running(self, paunch: f32) -> (Vec3, Quat) {
        let (_, pos, rot) = self.pose(paunch);
        match self {
            Self::Rifle | Self::Sniper => (
                Vec3::new(0.12, 1.16, -0.23) - Vec3::Z * paunch * 1.3,
                Quat::from_euler(EulerRot::YXZ, 1.0, 0.42, 0.0),
            ),
            _ => (pos, rot),
        }
    }
    /// Boca del arma local, cadencia (s), velocidad (m/s) y caída del
    /// proyectil (m/s²).
    fn ballistics(self) -> (Vec3, f32, f32, f32) {
        match self {
            Self::Launcher => (Vec3::new(0.0, 0.02, -0.60), 0.8, 30.0, 3.0),
            Self::Rifle => (Vec3::new(0.0, 0.03, -0.63), 0.14, 400.0, 1.0),
            Self::Pistol => (Vec3::new(0.0, 0.02, -0.17), 0.32, 250.0, 1.0),
            Self::Sniper => (Vec3::new(0.0, 0.03, -0.70), 1.1, 600.0, 0.8),
        }
    }
    /// Daño de una bala; `None` si el arma lanza explosivos.
    fn bullet_damage(self) -> Option<f32> {
        match self {
            Self::Launcher => None,
            Self::Rifle => Some(16.0),
            Self::Pistol => Some(11.0),
            Self::Sniper => Some(72.0),
        }
    }
    /// Modelo CC0 de Quaternius (`assets/quaternius/`): archivo, escala a
    /// metros y desplazamiento local. Los GLB traen la boca hacia +X y
    /// escala de autor; al instanciarlos se giran a −Z (frente del grupo)
    /// y se alinean con los agarres de arriba: rifle de 0,93 m con la
    /// empuñadura en el origen, pistola de 0,22 m y lanzamisiles de
    /// 0,94 m con sección de 0,16×0,25 m, adelgazado en Y/Z (el
    /// original es un tubo corto y gordo que cliparía con la cabeza),
    /// con el eje del tubo a y≈0,02 y la boca en z≈−0,59.
    fn model(self) -> (&'static str, Vec3, Vec3, f32) {
        match self {
            // El lanzamisiles trae la boca (tres ojivas) hacia −X, al
            // contrario que rifle y pistola: giro Y negativo.
            Self::Launcher => (
                "launcher",
                Vec3::new(0.72, 0.34, 0.34),
                Vec3::new(0.0, -0.11, -0.03),
                -std::f32::consts::FRAC_PI_2,
            ),
            Self::Rifle => (
                "rifle",
                Vec3::splat(0.17),
                Vec3::new(0.0, -0.092, 0.029),
                std::f32::consts::FRAC_PI_2,
            ),
            Self::Pistol => (
                "pistol",
                Vec3::splat(0.121),
                Vec3::new(0.0, -0.054, 0.014),
                std::f32::consts::FRAC_PI_2,
            ),
            // El francotirador reutiliza el fusil de Quaternius, algo más grande.
            Self::Sniper => (
                "rifle",
                Vec3::splat(0.175),
                Vec3::new(0.0, -0.092, 0.029),
                std::f32::consts::FRAC_PI_2,
            ),
        }
    }
}

/// Arma equipada y estado del agarre que consume el IK en PostUpdate:
/// objetivos de mano y direcciones en espacio de la raíz visual, con
/// pesos suavizados de apuntado y de agarre (transición al cambiar).
/// Muelle del apuntado (peso del arma y transición de cámara).
pub const AIM_SPRING_HZ: f32 = 5.0;
pub const AIM_SPRING_DAMPING: f32 = 0.7;

#[derive(Resource, Debug, Clone, Copy)]
pub struct GripState {
    pub kind: WeaponKind,
    aim_spring: FloatSpring,
    grip_weight: f32,
    grips: [Vec3; 2],
    hand_dirs: [Vec3; 2],
    hand_ups: [Vec3; 2],
    /// Cuánto va suelta la mano del arma, con la zancada (0 a 1).
    loose: f32,
    /// Sitio y giro del arma sin apuntar, sin los tirones de cada paso.
    carry: Option<(Vec3, Quat)>,
    /// Inclinación de la cámara (rad).
    pitch: f32,
    /// Barriga de más de quien la lleva (m).
    paunch: f32,
    /// Lo que el hombro derecho se aparta de [`SHOULDER`], y el arma con él (m).
    sway: Vec3,
    /// Boca del arma al apuntar, vista desde los pies.
    tip: Vec3,
    /// Apunta sin que nadie pulse nada, para fotos y pruebas.
    pub demo: bool,
    /// Manos vacías (tecla 5).
    pub unarmed: bool,
    /// Guarda el arma un momento: tiene los puños en alto (`crate::fists`).
    pub stowed: bool,
    /// Mano abierta, sin cerrar los dedos.
    open: bool,
}

impl Default for GripState {
    fn default() -> Self {
        let kind = std::env::var("OC_GRIP_DEMO")
            .ok()
            .and_then(|v| WeaponKind::from_name(&v))
            .or_else(|| {
                std::env::var("OC_WEAPON")
                    .ok()
                    .and_then(|v| WeaponKind::from_name(&v))
            })
            .unwrap_or(WeaponKind::Launcher);
        Self {
            kind,
            aim_spring: FloatSpring::new(0.0),
            grip_weight: 0.0,
            grips: [Vec3::ZERO; 2],
            hand_dirs: [Vec3::NEG_Z; 2],
            hand_ups: [Vec3::Y; 2],
            loose: 0.0,
            carry: None,
            pitch: 0.0,
            paunch: crate::figures::cast().identities[crate::figures::player_identity()].paunch,
            sway: Vec3::ZERO,
            tip: Vec3::ZERO,
            demo: grip_demo().is_some(),
            unarmed: false,
            stowed: false,
            open: false,
        }
    }
}

impl GripState {
    /// Peso de apuntado ya suavizado por el muelle (0 a 1).
    pub fn aim_weight(&self) -> f32 {
        self.aim_spring.value.clamp(0.0, 1.0)
    }

    /// Para las pruebas.
    pub fn test_with_aim(aim: f32) -> Self {
        Self {
            aim_spring: FloatSpring::new(aim),
            ..Self::default()
        }
    }

    /// Deja las manos en sus sitios del arma puesta en `pos` y girada `rot`.
    fn hold(&mut self, pos: Vec3, rot: Quat) {
        let kind = self.kind;
        self.grips = kind.grips().map(|at| pos + rot * at);
        self.hand_dirs = kind.hand_dirs().map(|way| (rot * way).normalize_or_zero());
        self.hand_ups = kind.hand_ups().map(|way| (rot * way).normalize_or_zero());
    }
}

fn grip_demo() -> Option<WeaponKind> {
    std::env::var("OC_GRIP_DEMO")
        .ok()
        .and_then(|v| WeaponKind::from_name(&v))
}

/// Modo apuntado activo: cámara al hombro, mira visible, personaje orientado
/// a la mira (lo aplican `player::third_person_camera` y `smooth_player_facing`).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Aiming(pub bool);

/// Disparo efectuado: lo consume el módulo de sonido para cada arma.
#[derive(Message, Debug, Clone, Copy)]
pub struct ShotFired {
    pub kind: WeaponKind,
    /// Desde dónde, si no es el jugador: de lejos se oye menos.
    pub from: Option<Vec3>,
}

/// Explosión en un punto: la aplica `city_app` sobre los nodos estructurales.
#[derive(Message, Debug, Clone, Copy)]
pub struct Explosion {
    pub pos: Vec3,
    /// Hacia dónde iba el proyectil (cero si no lo hubo, como un coche).
    pub dir: Vec3,
    pub radius_m: f32,
    /// Daño en el centro (un paño de fachada tiene 400 de vida).
    pub damage: f32,
    /// Empuje en el centro (N·s).
    pub force: f32,
}

/// Impacto de bala: daño solo a lo que toca. La huella, en [`Impact`].
#[derive(Message, Debug, Clone, Copy)]
pub struct BulletHit {
    pub pos: Vec3,
    pub dir: Vec3,
    pub target: Option<Entity>,
    pub damage: f32,
    /// En una persona, según dónde da (cabeza, cuerpo, piernas).
    pub zone: f32,
}

/// Sistemas que emiten [`Explosion`]. Quien reacciona a ella va detrás para
/// que luz, sonido, daño y rotura salgan en el mismo fotograma.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ExplosionSet;

/// Armas que tienes y su munición: cargador y reserva por arma, y recarga en curso (arma,
/// segundos que quedan). Se compran en la armería (`crate::shop`).
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Ammo {
    pub mag: [u32; 4],
    pub reserve: [u32; 4],
    pub owned: [bool; 4],
    pub reloading: Option<(WeaponKind, f32)>,
}

impl Ammo {
    /// Al empezar: la pistola y cuatro cargadores más.
    pub fn starting() -> Self {
        let pistol = WeaponKind::Pistol;
        let mut a = Self { mag: [0; 4], reserve: [0; 4], owned: [false; 4], reloading: None };
        a.give(pistol, pistol.magazine() * 5);
        a
    }

    /// Arma nueva con `rounds` balas, o más balas para la que ya tienes.
    pub fn give(&mut self, kind: WeaponKind, rounds: u32) {
        let i = kind.index();
        let load = if self.owned[i] { 0 } else { kind.magazine().min(rounds) };
        self.owned[i] = true;
        self.mag[i] += load;
        self.reserve[i] = (self.reserve[i] + rounds - load).min(MAX_RESERVE);
    }

    /// Pasa balas de la reserva al cargador hasta llenarlo.
    fn refill(&mut self, kind: WeaponKind) {
        let i = kind.index();
        let n = kind.magazine().saturating_sub(self.mag[i]).min(self.reserve[i]);
        self.mag[i] += n;
        self.reserve[i] -= n;
    }

    /// Empieza a recargar si hay con qué.
    fn reload(&mut self, kind: WeaponKind) -> bool {
        let can = self.reloading.is_none() && self.reserve[kind.index()] > 0 && self.mag[kind.index()] < kind.magazine();
        if can {
            self.reloading = Some((kind, kind.reload_s()));
        }
        can
    }
}

/// Tope de balas guardadas por arma.
pub const MAX_RESERVE: u32 = 999;

/// Las demos y las escenas de prueba usan cualquier arma. Con `OC_ARMAS=1`, también una partida.
fn full_arsenal() -> bool {
    ["OC_ARMAS", "OC_WEAPON", "OC_GRIP_DEMO", "OC_WEAPON_DEMO", "OC_HUD_DEMO", "OC_PRUEBA", "OC_MISILES", "OC_PRUEBA_CASOS"].iter().any(|v| std::env::var_os(v).is_some())
}

/// Todas las armas y balas de sobra.
impl Default for Ammo {
    fn default() -> Self {
        Self {
            reserve: [MAX_RESERVE; 4],
            owned: [true; 4],
            mag: [
                WeaponKind::Launcher.magazine(),
                WeaponKind::Rifle.magazine(),
                WeaponKind::Pistol.magazine(),
                WeaponKind::Sniper.magazine(),
            ],
            reloading: None,
        }
    }
}

#[derive(Component)]
pub struct WeaponGroup(WeaponKind);

#[derive(Component)]
pub struct Projectile {
    kind: WeaponKind,
    /// Llama del misil (hija), para el parpadeo en vuelo.
    flame: Option<Entity>,
    vel: Vec3,
    /// Metros hasta la siguiente bocanada de la estela.
    trail_in: f32,
    age: f32,
    gravity: f32,
    /// Bala de un agente: puede dar al jugador.
    police: Option<PoliceBullet>,
}

#[derive(Debug, Clone, Copy)]
struct PoliceBullet {
    /// Coches tras los que se cubre quien dispara: la bala les pasa por encima.
    cover: [Option<Entity>; 2],
}

#[derive(Component)]
struct BlastLight {
    age: f32,
    peak: f32,
}

/// Chispa incandescente con balística simple.
#[derive(Component)]
pub struct Spark {
    vel: Vec3,
    age: f32,
    life: f32,
    /// Grosor (m); el largo sale de la velocidad.
    width: f32,
}

/// Malla y materiales de chispa, comunes a todas las explosiones: de recién
/// salida a casi apagada.
#[derive(Resource, Default)]
pub struct SparkAssets(Option<(Handle<Mesh>, [Handle<StandardMaterial>; 4])>);

impl SparkAssets {
    fn get(&mut self, cube: impl FnOnce() -> Handle<Mesh>, materials: &mut Assets<StandardMaterial>) -> &(Handle<Mesh>, [Handle<StandardMaterial>; 4]) {
        self.0.get_or_insert_with(|| {
            // De naranja vivo a rojo oscuro: se apagan mientras caen.
            let mats = [(1.0, 0.62, 0.22, 9.0), (1.0, 0.45, 0.10, 6.0), (0.85, 0.25, 0.04, 3.0), (0.35, 0.08, 0.02, 0.8)]
                .map(|(r, g, b, k)| {
                    materials.add(StandardMaterial {
                        // Más claro que el blanco: es lo que enciende el resplandor.
                        base_color: LinearRgba::rgb(r * k, g * g * k, b * b * k).into(),
                        unlit: true,
                        ..default()
                    })
                });
            (cube(), mats)
        })
    }

    /// Chispas de una bala contra el metal.
    #[allow(clippy::too_many_arguments)]
    pub fn throw(&mut self, commands: &mut Commands, assets: &AssetServer, materials: &mut Assets<StandardMaterial>, rng: &mut FxRng, count: u32, at: Vec3, out: Vec3) {
        let (mesh, mats) = self.get(|| assets.add(Cuboid::new(1.0, 1.0, 1.0).into()), materials);
        for _ in 0..count {
            let vel = (out + rng.dir() * 0.75).normalize_or(out) * rng.range(2.5, 8.0);
            commands.spawn((
                Spark { vel, age: 0.0, life: rng.range(0.12, 0.40), width: rng.range(0.0025, 0.005) },
                NoMarks,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(mats[0].clone()),
                bevy::light::NotShadowCaster,
                Transform::from_translation(at).with_scale(Vec3::ZERO),
                Visibility::default(),
            ));
        }
    }
}

/// RNG determinista pequeño para el FX (misma explosión, mismo aspecto).
pub struct FxRng(u32);
impl FxRng {
    pub fn at(p: Vec3) -> Self {
        Self(((p.x * 311.0) as i32 ^ (p.y * 733.0) as i32 ^ (p.z * 97.0) as i32) as u32 | 1)
    }

    pub fn f32(&mut self) -> f32 {
        let mut x = if self.0 == 0 { 0x9e37_79b9 } else { self.0 };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / (1 << 24) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
    pub fn u32(&mut self) -> u32 {
        let _ = self.f32();
        self.0
    }
    pub fn dir(&mut self) -> Vec3 {
        Vec3::new(
            self.range(-1.0, 1.0),
            self.range(-0.35, 1.0),
            self.range(-1.0, 1.0),
        )
        .normalize_or_zero()
    }
}

/// Los brazos ya están donde los pide el arma.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ArmsSet;

pub struct WeaponPlugin;

impl Plugin for WeaponPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::bullet_marks::BulletMarksPlugin)
            .init_resource::<SparkAssets>()
            .init_resource::<crate::config::DestructionConfig>()
            .init_resource::<Aiming>()
            .insert_resource(GripState { kind: if full_arsenal() { GripState::default().kind } else { WeaponKind::Pistol }, ..default() })
            .insert_resource(if full_arsenal() { Ammo::default() } else { Ammo::starting() })
            .add_message::<Explosion>()
            .add_message::<BulletHit>()
            .add_message::<ShotFired>()
            .add_message::<PlayerHurt>()
            .init_resource::<PoliceFire>()
            .add_systems(
                Update,
                (
                    attach_weapons,
                    update_aiming,
                    fire,
                    step_projectiles.in_set(ExplosionSet),
                    // Antes de que el golpe rompa lo que toca.
                    crate::bullet_marks::mark.in_set(ExplosionSet),
                    step_fx,
                    demo_stats,
                )
                    .chain()
                    .run_if(crate::game::not_paused),
            )
            // IK de brazos y curl de dedos: después de que la animación
            // escriba los huesos y antes de propagar transformaciones.
            .add_systems(
                PostUpdate,
                (apply_grips, hold_sidearms)
                    .in_set(ArmsSet)
                    .after(AnimationSystems)
                    .before(TransformSystems::Propagate),
            );
    }
}

/// Armas de Quaternius (CC0, `assets/quaternius/`) colgando de la raíz
/// visual del jugador: solo se ve la equipada; su transform lo pone
/// `update_aiming` y las manos llegan a sus agarres por IK. El
/// lanzamisiles lleva además una empuñadura delantera procedural bajo
/// el tubo, porque el modelo solo trae la trasera y la mano izquierda
/// quedaría agarrando el aire.
fn attach_weapons(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<AssetServer>,
    visual: Query<Entity, With<PlayerVisualRoot>>,
    existing: Query<(), With<WeaponGroup>>,
) {
    if !existing.is_empty() {
        return;
    }
    let Ok(root) = visual.single() else { return };
    for kind in [WeaponKind::Launcher, WeaponKind::Rifle, WeaponKind::Pistol, WeaponKind::Sniper] {
        let (aim_pos, _, _) = kind.pose(0.0);
        let group = commands
            .spawn((
                Name::new(kind.label()),
                WeaponGroup(kind),
                Transform::from_translation(aim_pos),
                Visibility::Hidden,
                ChildOf(root),
            ))
            .id();
        let (file, scale, offset, yaw) = kind.model();
        let scene =
            assets.load(GltfAssetLabel::Scene(0).from_asset(format!("quaternius/{file}.glb")));
        commands.spawn((
            Name::new(format!("quaternius {file}")),
            WorldAssetRoot(scene),
            Transform::from_translation(offset)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(scale),
            Visibility::default(),
            ChildOf(group),
        ));
        if kind == WeaponKind::Launcher {
            let dark = materials.add(StandardMaterial {
                base_color: Color::srgb(0.10, 0.11, 0.10),
                metallic: 0.3,
                perceptual_roughness: 0.6,
                ..default()
            });
            // Empuñadura delantera: cilindro vertical bajo el tubo, en el
            // agarre izquierdo, con una abrazadera que lo une al tubo.
            commands.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.021, 0.14))),
                MeshMaterial3d(dark.clone()),
                Transform::from_translation(Vec3::new(0.0, -0.125, -0.12))
                    .with_rotation(Quat::from_rotation_x(0.18)),
                ChildOf(group),
            ));
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.05, 0.05, 0.07))),
                MeshMaterial3d(dark),
                Transform::from_translation(Vec3::new(0.0, -0.055, -0.12)),
                ChildOf(group),
            ));
        }
    }
}

pub fn update_aiming(
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<CameraMode>,
    driving: Res<Driving>,
    mut aiming: ResMut<Aiming>,
    mut grip: ResMut<GripState>,
    mut ammo: ResMut<Ammo>,
    mut cam: Query<&mut MainCamera>,
    mut weapons: Query<(&WeaponGroup, &mut Visibility)>,
    player: Query<&Transform, (With<PlayerCharacter>, Without<WeaponGroup>)>,
    mut notice: MessageWriter<Notice>,
) {
    // Cambio de arma con 1/2/3/4: el peso de agarre cae y vuelve a subir,
    // así los brazos transitan en vez de teletransportarse al nuevo agarre.
    for (key, kind) in [
        (KeyCode::Digit1, WeaponKind::Launcher),
        (KeyCode::Digit2, WeaponKind::Rifle),
        (KeyCode::Digit3, WeaponKind::Pistol),
        (KeyCode::Digit4, WeaponKind::Sniper),
    ] {
        if keys.just_pressed(key) && !ammo.owned[kind.index()] {
            notice.write(Notice(format!("No tienes {}: cómpralo en la armería", kind.short_label().to_lowercase())));
        } else if keys.just_pressed(key) && (grip.kind != kind || grip.unarmed) {
            grip.kind = kind;
            grip.unarmed = false;
            grip.grip_weight = 0.15;
            notice.write(Notice(kind.label().into()));
        }
    }
    if keys.just_pressed(KeyCode::Digit5) && !grip.unarmed {
        grip.unarmed = true;
        notice.write(Notice("Manos vacías".into()));
    }
    // Recarga: automática al vaciar el cargador o manual con T
    // (la R ya es apuntar). Al terminar, cargador lleno.
    if let Some((kind, left)) = ammo.reloading {
        let left = left - time.delta_secs();
        if left <= 0.0 {
            ammo.refill(kind);
            ammo.reloading = None;
        } else {
            ammo.reloading = Some((kind, left));
        }
    }
    if keys.just_pressed(KeyCode::KeyT) && ammo.reload(grip.kind) {
        notice.write(Notice(format!("Recargando {}", grip.kind.short_label().to_lowercase())));
    }
    let demo = demo().filter(|d| time.elapsed_secs() >= d.1);
    aiming.0 = demo.is_some()
        || grip.demo
        || (*mode == CameraMode::ThirdPerson
            && !grip.unarmed
            && driving.0.is_none()
            && (mouse.pressed(MouseButton::Right) || keys.pressed(KeyCode::KeyR)));
    // Depuración/capturas: la demo apunta a la fachada objetivo, siempre igual.
    if let Some((target, ..)) = demo && let (Ok(mut c), Ok(pt)) = (cam.single_mut(), player.single()) {
        let dir = target - (pt.translation + Vec3::Y * 1.6);
        c.yaw = (-dir.x).atan2(-dir.z);
        c.pitch = dir.y.atan2(dir.x.hypot(dir.z));
    }
    // Pesos suavizados: apuntado (reposo→hombro) y agarre (al cambiar).
    let dt = time.delta_secs().min(0.05);
    let aim_target = if aiming.0 { 1.0 } else { 0.0 };
    grip.aim_spring.step(aim_target, AIM_SPRING_HZ, AIM_SPRING_DAMPING, dt);
    let held = if grip.unarmed { 0.0 } else { 1.0 };
    grip.grip_weight += (held - grip.grip_weight) * (1.0 - (-dt * 7.0).exp());
    let pitch = cam.single().map(|c| c.pitch).unwrap_or(0.0);
    let kind = grip.kind;
    grip.pitch = pitch;
    grip.tip = kind.aimed(grip.paunch, pitch) + grip.sway + Quat::from_rotation_x(pitch) * kind.ballistics().0;
    for (group, mut vis) in &mut weapons {
        // Al volante no lleva nada en las manos.
        *vis = if group.0 == kind && driving.0.is_none() && !grip.unarmed && !grip.stowed { Visibility::Inherited } else { Visibility::Hidden };
    }
}

#[allow(clippy::too_many_arguments)]
pub fn fire(
    mut demo_fired: Local<bool>,
    mut cooldown: Local<f32>,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    aiming: Res<Aiming>,
    cursor: Query<&CursorOptions, With<PrimaryWindow>>,
    spatial: SpatialQuery,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    player: Query<(Entity, &Transform), With<PlayerCharacter>>,
    cam: Query<&Transform, With<MainCamera>>,
    (grip, cue, bloom, scripted): (Res<GripState>, Option<Res<crate::game::FireCue>>, Option<Res<crate::feel::FeelBloom>>, Option<Res<crate::game::Scripted>>),
    mut ammo: ResMut<Ammo>,
    (mut crimes, mut shots, mut notice): (MessageWriter<crate::crime::Crime>, MessageWriter<ShotFired>, MessageWriter<Notice>),
    people: Query<(&Transform, Option<&Pedestrian>), Or<(With<Pedestrian>, With<RocketboxPed>)>>,
) {
    *cooldown = (*cooldown - time.delta_secs()).max(0.0);
    let demo_fire = !*demo_fired && demo().is_some_and(|d| cue.map_or(time.elapsed_secs() >= d.2, |c| c.0));
    if demo_fire {
        *demo_fired = true;
    }
    let grabbed = cursor
        .single()
        .is_ok_and(|c| c.grab_mode != CursorGrabMode::None);
    if !aiming.0
        || *cooldown > 0.0
        || !(demo_fire || ((grabbed || scripted.is_some()) && mouse.just_pressed(MouseButton::Left)))
    {
        return;
    }
    // Sin balas o recargando esa arma: no dispara (y arranca recarga).
    if ammo.reloading.is_some_and(|(k, _)| k == grip.kind) {
        return;
    }
    if ammo.mag[grip.kind.index()] == 0 {
        if !ammo.reload(grip.kind) && ammo.reloading.is_none() {
            notice.write(Notice("Sin munición: compra más en la armería".into()));
        }
        return;
    }
    let (Ok((pe, pt)), Ok(ct)) = (player.single(), cam.single()) else {
        return;
    };
    ammo.mag[grip.kind.index()] -= 1;
    if ammo.mag[grip.kind.index()] == 0 {
        ammo.reload(grip.kind);
    }
    let (_, cooldown_s, speed, gravity) = grip.kind.ballistics();
    *cooldown = cooldown_s;
    // Punto de mira: primer impacto del rayo central de la cámara.
    // La demo dispara adonde apunta, esté donde esté la cámara.
    let eye = demo().map_or(*ct, |d| Transform::from_translation(pt.translation + Vec3::Y * 0.6).looking_at(d.0, Vec3::Y));
    let ct = &eye;
    let cam_fwd = ct.forward().as_vec3();
    let filter = SpatialQueryFilter::from_excluded_entities([pe]);
    let aim_point = if let Some((target, ..)) = demo() {
        target
    } else {
        Dir3::new(cam_fwd)
            .ok()
            .and_then(|d| spatial.cast_ray(ct.translation, d, 220.0, true, &filter))
            .map_or(ct.translation + cam_fwd * 120.0, |h| {
                ct.translation + cam_fwd * h.distance
            })
    };
    // La gente no tiene colisionador: sin mirarla aparte, la bala iba hacia la
    // pared de detrás y, con la cámara al hombro, pasaba al lado.
    let start = ct.translation + cam_fwd * (pt.translation - ct.translation).dot(cam_fwd).max(0.0);
    let aim_point = people
        .iter()
        .filter(|(_, ped)| ped.is_none_or(|p| p.placed))
        .filter_map(|(t, ped)| crate::people::hits_body(start, aim_point, crate::people::body(t, ped.is_none()), crate::people::BODY_RADIUS_M))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(aim_point, |(s, _)| start + cam_fwd * s);
    // Sale de la boca del arma, con el personaje mirando adonde la cámara.
    let heading = Quat::from_rotation_y((-cam_fwd.x).atan2(-cam_fwd.z));
    let origin = pt.translation - Vec3::Y * FLOAT_HEIGHT_M + heading * grip.tip;
    let dir = (aim_point - origin).normalize_or_zero();
    // Dispersión opcional de game feel: solo crece en ráfaga; OC_FEEL_BLOOM=0 la apaga.
    let dir = bloom.as_ref().map_or(dir, |b| {
        crate::feel::apply_bloom(dir, if b.enabled { b.deg } else { 0.0 }, time.elapsed().as_nanos() as u64)
    });
    let kind = grip.kind;
    let projectile = commands
        .spawn((
            Name::new("proyectil"),
            Projectile {
                kind,
                flame: None,
                vel: dir * speed,
                trail_in: 0.0,
                age: 0.0,
                gravity,
                police: None,
            },
            Transform::from_translation(origin).looking_at(origin + dir, Vec3::Y),
            Visibility::default(),
        ))
        .id();
    // Forma del proyectil, frente a −Z: misil con cuerpo, ojiva, aletas
    // y llama para el lanzamisiles; trazadora fina para rifle y pistola.
    let mut part = |mesh: Handle<Mesh>, mat: Handle<StandardMaterial>, tf: Transform| {
        commands
            .spawn((Mesh3d(mesh), MeshMaterial3d(mat), tf, ChildOf(projectile)))
            .id()
    };
    match kind {
        WeaponKind::Launcher => {
            let olive = materials.add(StandardMaterial {
                base_color: Color::srgb(0.23, 0.30, 0.16),
                metallic: 0.25,
                perceptual_roughness: 0.55,
                ..default()
            });
            let dark = materials.add(StandardMaterial {
                base_color: Color::srgb(0.09, 0.09, 0.10),
                metallic: 0.4,
                perceptual_roughness: 0.5,
                ..default()
            });
            let z90 = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
            // Cuerpo y banda trasera.
            part(
                meshes.add(Cylinder::new(0.045, 0.52)),
                olive.clone(),
                Transform::from_translation(Vec3::new(0.0, 0.0, 0.02)).with_rotation(z90),
            );
            part(
                meshes.add(Cylinder::new(0.05, 0.07)),
                dark.clone(),
                Transform::from_translation(Vec3::new(0.0, 0.0, 0.24)).with_rotation(z90),
            );
            // Ojiva cónica con punta de espoleta.
            part(
                meshes.add(Cone::new(0.045, 0.20)),
                olive,
                Transform::from_translation(Vec3::new(0.0, 0.0, -0.34))
                    .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            );
            part(
                meshes.add(Cylinder::new(0.012, 0.07)),
                dark.clone(),
                Transform::from_translation(Vec3::new(0.0, 0.0, -0.47)).with_rotation(z90),
            );
            // Cuatro aletas en cruz en la cola.
            for i in 0..4 {
                let a = i as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4;
                part(
                    meshes.add(Cuboid::new(0.004, 0.11, 0.13)),
                    dark.clone(),
                    Transform::from_translation(Vec3::new(a.cos() * 0.055, a.sin() * 0.055, 0.22))
                        .with_rotation(Quat::from_rotation_z(a - std::f32::consts::FRAC_PI_2)),
                );
            }
            // Llama del motor: un chorro de luz hacia atrás, parpadea en vuelo.
            let flame = part(meshes.add(car_effects::nitro::jet_mesh(exhaust, EXHAUST_SHELLS)), materials.add(car_effects::nitro::jet_material()), Transform::from_xyz(0.0, 0.0, 0.27));
            commands.entity(flame).insert(bevy::light::NotShadowCaster);
            commands.entity(projectile).insert(Projectile {
                kind,
                flame: Some(flame),
                vel: dir * speed,
                trail_in: 0.0,
                age: 0.0,
                gravity,
                police: None,
            });
        }
        WeaponKind::Rifle | WeaponKind::Pistol | WeaponKind::Sniper => {
            part(
                meshes.add(Cuboid::new(0.012, 0.012, 0.16)),
                materials.add(StandardMaterial {
                    base_color: Color::srgb(1.0, 0.75, 0.3),
                    emissive: LinearRgba::rgb(5.0, 3.0, 0.8),
                    ..default()
                }),
                Transform::default(),
            );
        }
    }
    spawn_muzzle_fx(&mut commands, origin, dir, kind);
    shots.write(ShotFired { kind, from: None });
    crimes.write(crate::crime::Crime { kind: crate::crime::CrimeKind::Shot, pos: pt.translation });
}

/// Fogonazo de boca (rifle/pistola) y rebufo trasero (lanzamisiles):
/// bocanadas aditivas brevísimas y humo que se disipa, sin esferas.
fn spawn_muzzle_fx(commands: &mut Commands, origin: Vec3, dir: Vec3, kind: WeaponKind) {
    let mut rng = FxRng(0x51ab_3f07 ^ (origin.x * 131.0) as u32 ^ ((origin.z * 57.0) as u32) << 8);
    match kind {
        WeaponKind::Rifle | WeaponKind::Pistol | WeaponKind::Sniper => {
            for (size, life, color, alpha) in [
                (0.42, 0.07, [1.0, 0.62, 0.16], 0.95),
                (0.24, 0.05, [1.0, 0.88, 0.55], 1.0),
            ] {
                let mut flash = Puff::new(dir * 1.6, size, 2.2, life, color, alpha);
                flash.additive = true;
                flash.fade_exp = 1.8;
                flash.seed = rng.u32();
                commands.spawn((
                    flash,
                    Transform::from_translation(origin + dir * 0.08),
                    Visibility::default(),
                ));
            }
            let mut smoke = Puff::new(
                dir * 0.7 + Vec3::Y * 0.35,
                0.22,
                0.9,
                0.55,
                [0.72, 0.70, 0.66],
                0.30,
            );
            smoke.drag = 2.0;
            smoke.seed = rng.u32();
            commands.spawn((
                smoke,
                Transform::from_translation(origin + dir * 0.12),
                Visibility::default(),
            ));
        }
        WeaponKind::Launcher => {
            // Rebufo pegado a la boca trasera del tubo: la cámara va detrás del
            // personaje, así que ni sale lejos ni crece hasta taparlo.
            let rear = origin - dir * 1.0;
            for _ in 0..6 {
                let vel = -dir * rng.range(1.2, 2.4) + rng.dir() * 0.5 - Vec3::Y * 0.3;
                let grey = rng.range(0.62, 0.78);
                let mut puff = Puff::new(vel, rng.range(0.12, 0.22), 2.2, rng.range(0.28, 0.5), [grey, grey * 0.97, grey * 0.92], 0.24);
                puff.drag = 5.0;
                puff.rise = 0.2;
                puff.seed = rng.u32();
                commands.spawn((puff, Transform::from_translation(rear + rng.dir() * 0.05), Visibility::default()));
            }
            for (size, life, color, alpha) in [(0.26, 0.08, [1.0, 0.62, 0.18], 0.9), (0.14, 0.06, [1.0, 0.88, 0.55], 1.0)] {
                let mut flash = Puff::new(-dir * 1.0, size, 1.8, life, color, alpha);
                flash.additive = true;
                flash.fade_exp = 1.8;
                flash.seed = rng.u32();
                commands.spawn((flash, Transform::from_translation(rear), Visibility::default()));
            }
        }
    }
}

/// Separación entre bocanadas de la estela del misil (m).
const TRAIL_STEP_M: f32 = 0.32;

/// Capas de la llama: al misil se le sigue de cerca y con pocas se le ven los anillos.
const EXHAUST_SHELLS: u32 = 14;

/// Llama del misil en la capa `k` (0 = la de dentro) a la distancia `s` de la tobera: radio (m) y luz.
/// Casi blanca en el centro, naranja en el borde y roja en la punta.
fn exhaust(s: f32, k: f32) -> (f32, [f32; 3]) {
    let radius = 0.034 * (1.0 - s).sqrt() + 0.052 * (std::f32::consts::PI * s.powf(0.5)).sin().max(0.0);
    let cold = (s * 0.8 + 0.55 * k).clamp(0.0, 1.0);
    let light = (1.0 - s).powf(0.7) * (1.0 - 0.92 * k).powf(1.2) * 6.0 / EXHAUST_SHELLS as f32;
    let mix = |hot: f32, edge: f32| (hot + (edge - hot) * cold) * light;
    (radius * (0.2 + 0.8 * k), [mix(1.10, 1.30), mix(0.80, 0.34), mix(0.38, 0.03)])
}

/// Misil sin jugador ni cuerpo visible, para la escena de prueba
/// (`crate::diag`): vuelo, impacto y explosión son los del juego.
pub fn spawn_test_missile(commands: &mut Commands, origin: Vec3, dir: Vec3) {
    let (_, _, speed, gravity) = WeaponKind::Launcher.ballistics();
    commands.spawn((
        Name::new("misil de prueba"),
        Projectile { kind: WeaponKind::Launcher, flame: None, vel: dir * speed, trail_in: 0.0, age: 0.0, gravity, police: None },
        Transform::from_translation(origin).looking_at(origin + dir, Vec3::Y),
        Visibility::default(),
    ));
}

/// Bala de rifle para la escena de prueba.
pub fn spawn_test_bullet(commands: &mut Commands, origin: Vec3, dir: Vec3) {
    let (_, _, speed, gravity) = WeaponKind::Rifle.ballistics();
    commands.spawn((
        Name::new("bala de prueba"),
        Projectile { kind: WeaponKind::Rifle, flame: None, vel: dir * speed, trail_in: 0.0, age: 0.0, gravity, police: None },
        Transform::from_translation(origin).looking_at(origin + dir, Vec3::Y),
        Visibility::default(),
    ));
}

/// Bala de un agente, con su fogonazo.
pub fn spawn_police_bullet(commands: &mut Commands, (mesh, material): &(Handle<Mesh>, Handle<StandardMaterial>), origin: Vec3, dir: Vec3, cover: [Option<Entity>; 2]) {
    let (_, _, speed, gravity) = WeaponKind::Pistol.ballistics();
    commands
        .spawn((
            Name::new("bala de la policía"),
            Projectile { kind: WeaponKind::Pistol, flame: None, vel: dir * speed, trail_in: 0.0, age: 0.0, gravity, police: Some(PoliceBullet { cover }) },
            Transform::from_translation(origin).looking_at(origin + dir, Vec3::Y),
            Visibility::default(),
        ))
        .with_child((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
    spawn_muzzle_fx(commands, origin, dir, WeaponKind::Pistol);
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn step_projectiles(
    time: Res<Time>,
    spatial: SpatialQuery,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    (mut materials, mut sparks, cfg): (ResMut<Assets<StandardMaterial>>, ResMut<SparkAssets>, Res<crate::config::DestructionConfig>),
    player: Query<(Entity, &Transform), (With<PlayerCharacter>, Without<Projectile>)>,
    mut projectiles: Query<(Entity, &mut Projectile, &mut Transform)>,
    mut flames: Query<&mut Transform, (Without<Projectile>, Without<PlayerCharacter>, Without<Pedestrian>, Without<RocketboxPed>)>,
    people: Query<(Entity, &Transform, Option<&Pedestrian>), (Or<(With<Pedestrian>, With<RocketboxPed>)>, Without<Projectile>)>,
    mut explosions: MessageWriter<Explosion>,
    (mut bullets, mut impacts): (MessageWriter<BulletHit>, MessageWriter<Impact>),
    (driving, grace, mut tally, mut hurt): (Option<Res<Driving>>, Option<Res<crate::respawn::RespawnGrace>>, ResMut<PoliceFire>, MessageWriter<PlayerHurt>),
) {
    let dt = time.delta_secs();
    let driven = driving.and_then(|d| d.0);
    let safe = grace.is_some_and(|g| g.left_s > 0.0);
    for (e, mut p, mut t) in &mut projectiles {
        p.age += dt;
        p.vel.y -= p.gravity * dt; // caída leve: es un cohete, no una bala
        let from = t.translation;
        let step = p.vel * dt;
        let dist = step.length();
        let mut hit: Option<Vec3> = None;
        // Lo tocado y la normal de su superficie.
        let mut touched: (Option<Entity>, Vec3) = (None, Vec3::Y);
        let mut zone = 1.0;
        if dist > 1e-5
            && let Ok(dir) = Dir3::new(step / dist)
        {
            let mut filter = match player.single() {
                Ok((pe, _)) => SpatialQueryFilter::from_excluded_entities([pe, e]),
                Err(_) => SpatialQueryFilter::from_excluded_entities([e]),
            };
            filter.excluded_entities.extend(p.police.iter().flat_map(|b| b.cover).flatten());
            if let Some(h) = spatial.cast_ray(from, dir, dist, true, &filter) {
                hit = Some(from + (step / dist) * h.distance);
                touched = (Some(h.entity), h.normal);
            }
            // Las personas no tienen colisionador: se mira si el proyectil pasa
            // por su cuerpo, de pie o tumbado. El misil también les explota.
            // Las balas de la policía solo buscan al jugador.
            if p.police.is_some() {
                let reach = hit.map_or(dist, |h| h.distance(from));
                if driven.is_none()
                    && let Ok((pe, pt)) = player.single()
                    && let feet = pt.translation - Vec3::Y * FLOAT_HEIGHT_M
                    && let Some((s, _)) = crate::people::hits_body(from, from + *dir * reach, (feet, feet + Vec3::Y * 1.75), crate::people::BODY_RADIUS_M)
                {
                    hit = Some(from + *dir * s);
                    touched = (Some(pe), -*dir);
                }
            } else {
                let reach = hit.map_or(dist, |h| h.distance(from));
                let body = people
                    .iter()
                    .filter(|(_, _, ped)| ped.is_none_or(|p| p.placed))
                    .filter_map(|(pe, pt, ped)| {
                        crate::people::hits_body(from, from + *dir * reach, crate::people::body(pt, ped.is_none()), crate::people::BODY_RADIUS_M)
                            .map(|(s, h)| (s, pe, from + *dir * s, crate::people::zone(h)))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, pe, at, z)) = body {
                    zone = z;
                    hit = Some(at);
                    touched = (Some(pe), -*dir);
                }
            }
        }
        let next = from + step;
        let floor = crate::ground::ground(next) + 0.16;
        if hit.is_none() && next.y <= floor {
            hit = Some(next.with_y(floor));
        }
        if let Some(pos) = hit {
            commands.entity(e).despawn();
            let dir = p.vel.normalize_or_zero();
            if let Some(damage) = p.kind.bullet_damage() {
                let (target, normal) = touched;
                let on_player = p.police.is_some() && target.is_some_and(|t| player.contains(t));
                let on_ride = p.police.is_some() && target.is_some() && target == driven;
                // Lo que rompe la policía no se le apunta al jugador: sus balas solo
                // hacen daño a él y al coche que lleva.
                if p.police.is_none() || on_ride {
                    bullets.write(BulletHit { pos, dir, target, damage, zone });
                }
                if (on_player || on_ride) && !safe {
                    tally.hits += 1;
                    hurt.write(PlayerHurt { damage: if on_ride { DAMAGE_IN_CAR } else { DAMAGE }, cause: "disparo", source: Some(pos - p.vel.normalize_or_zero() * 10.0) });
                }
                let on_person = on_player || target.is_some_and(|t| people.contains(t));
                if on_person {
                    spawn_blood_fx(&mut commands, pos, normal);
                } else {
                    impacts.write(Impact { pos, dir, normal, target, flown: pos.distance(from) + (p.age - dt).max(0.0) * p.vel.length() });
                }
                continue;
            }
            explosions.write(Explosion { pos, dir, radius_m: cfg.blast_radius_m, damage: cfg.blast_damage, force: cfg.blast_force });
            spawn_blast_fx(&mut commands, &mut meshes, &mut materials, &mut sparks, pos, p.vel);
            // Marca de quemado en el suelo, hacia el tirador desde el impacto
            // (sobre la fachada quedaría flotando si el paño colapsa).
            let back = (-p.vel).with_y(0.0).normalize_or_zero();
            let scorch_xz = pos + back * 1.3;
            let ground_y = Dir3::new(Vec3::NEG_Y)
                .ok()
                .and_then(|d| {
                    spatial.cast_ray(
                        Vec3::new(scorch_xz.x, pos.y + 6.0, scorch_xz.z),
                        d,
                        40.0,
                        true,
                        &SpatialQueryFilter::from_excluded_entities([e]),
                    )
                })
                .map_or(crate::ground::ground(scorch_xz), |h| pos.y + 6.0 - h.distance);
            // Solo si el rayo llega al suelo de verdad: sobre un balcón
            // o escombro quedaba una mancha flotando a media altura.
            if ground_y < crate::ground::ground(scorch_xz) + 0.6 {
                commands.spawn((
                    Name::new("quemado en el suelo"),
                    Scorch {
                        radius_m: 2.6,
                        seed: ((pos.x * 13.0) as i32).unsigned_abs()
                            ^ ((pos.z * 7.0) as i32).unsigned_abs(),
                        strength: 0.80,
                        color: [0.035, 0.030, 0.026],
                    },
                    Transform::from_xyz(scorch_xz.x, ground_y + 0.03, scorch_xz.z)
                        .with_rotation(crate::ground::tilt(scorch_xz) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
                    Visibility::default(),
                ));
            }
            continue;
        }
        if p.age > 8.0 {
            commands.entity(e).despawn();
            continue;
        }
        t.translation = next;
        // El proyectil mira hacia su velocidad (el misil, con su llama).
        if p.vel.length_squared() > 1.0 {
            t.look_at(next + p.vel, Vec3::Y);
        }
        if let Some(flame) = p.flame
            && let Ok(mut ft) = flames.get_mut(flame)
        {
            let flicker = (p.age * 155.0).sin() * 0.6 + (p.age * 263.0).cos() * 0.4;
            ft.scale = Vec3::new(1.0 + 0.10 * flicker, 1.0 + 0.10 * flicker, 0.95 + 0.22 * flicker);
        }
        // Estela desde la cola, a tanto por metro: así no se abre con pocos fotogramas ni a cámara
        // lenta. Se tira mirando a lo largo de ella: nace fina para no tapar el blanco.
        if p.kind == WeaponKind::Launcher {
            let way = p.vel.normalize_or_zero();
            while p.trail_in <= dist {
                let tail = from + way * (p.trail_in - 0.75);
                p.trail_in += TRAIL_STEP_M;
                let mut rng = FxRng::at(tail * 29.0);
                // Tira a azul: el sol de tarde lo devuelve a gris.
                let grey = rng.range(0.88, 1.0);
                let mut puff = Puff::new(-way * 1.5 + rng.dir() * 0.35 + Vec3::Y * 0.25, rng.range(0.11, 0.19), 1.2, rng.range(1.2, 1.7), [grey * 0.74, grey * 0.79, grey], 0.40);
                puff.drag = 2.2;
                puff.rise = 0.30;
                puff.thin = true;
                puff.seed = rng.u32();
                commands.spawn((puff.formed(), Transform::from_translation(tail + rng.dir() * 0.03), Visibility::default()));
                // Lo recién salido aún arde.
                let mut ember = Puff::new(-way * 3.0, rng.range(0.07, 0.11), 0.6, 0.022, [1.0, 0.52, 0.14], 0.45);
                ember.additive = true;
                ember.seed = rng.u32();
                commands.spawn((ember.formed(), Transform::from_translation(tail), Visibility::default()));
            }
            p.trail_in -= dist;
        }
    }
}

/// Explosión con presencia (Nico, 2026-12-20: «casi sin fuego ni humo»):
/// fogonazo aditivo brevísimo, bola de fuego que lame la fachada, bola de
/// humo oscuro que sube escalonada y se disipa en ~2 s, polvo radial y
/// anillo de onda por el suelo. Sin esfera-sol y sin humo permanente:
/// a los 4 s no queda nada en el aire.
pub fn spawn_blast_fx(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    sparks: &mut SparkAssets,
    pos: Vec3,
    incoming_vel: Vec3,
) {
    let mut rng = FxRng(0xb00b_1e5 ^ (pos.x * 10.0) as u32 ^ ((pos.z * 10.0) as u32) << 8);
    let back = (-incoming_vel).with_y(0.0).normalize_or_zero();
    // Fogonazo brevísimo (0,18 s), no una esfera-sol. Mezcla normal con
    // naranja saturado: el aditivo sobre fachada crema se lavaba a rosa
    // pálido (captura t5900, 2026-12-20); solo el núcleo suma.
    for (size, grow, life, color, alpha, delay, additive) in [
        (3.4, 4.6, 0.20, [1.0, 0.55, 0.14], 0.92, 0.0, false),
        (2.2, 3.4, 0.24, [1.0, 0.70, 0.24], 0.90, 0.04, false),
        (1.4, 2.2, 0.12, [1.0, 0.88, 0.55], 1.0, 0.0, true),
    ] {
        let mut flash = Puff::new(Vec3::ZERO, size, grow, life, color, alpha);
        flash.drag = 6.0;
        flash.additive = additive;
        flash.delay = delay;
        flash.fade_exp = 1.6;
        flash.seed = rng.u32();
        commands.spawn((
            flash,
            Transform::from_translation(pos),
            Visibility::default(),
        ));
    }
    // Bola de fuego: bocanadas aditivas hacia el tirador y hacia arriba,
    // del amarillo casi blanco al naranja quemado.
    for _ in 0..16 {
        let vel = (rng.dir() * 0.85 + back * 0.75 + Vec3::Y * 0.45).normalize_or_zero()
            * rng.range(2.8, 6.0);
        let heat = rng.f32();
        let mut puff = Puff::new(
            vel,
            rng.range(1.2, 2.0),
            rng.range(2.4, 3.6),
            rng.range(0.5, 0.9),
            [1.0, 0.50 + 0.32 * heat, 0.10 + 0.20 * heat],
            0.85,
        );
        puff.drag = 2.6;
        puff.rise = 2.4;
        puff.delay = rng.range(0.0, 0.08);
        puff.fade_exp = 1.5;
        puff.seed = rng.u32();
        puff.spin = rng.range(-1.2, 1.2);
        commands.spawn((
            puff,
            Transform::from_translation(pos + rng.dir() * 0.4),
            Visibility::default(),
        ));
    }
    // Lenguas de fuego subiendo por la fachada tras el fogonazo.
    for _ in 0..7 {
        let side = Vec3::Y.cross(back).normalize_or_zero();
        let vel = Vec3::Y * rng.range(2.6, 4.2)
            + back * rng.range(0.4, 1.0)
            + side * rng.range(-0.8, 0.8);
        let mut puff = Puff::new(
            vel,
            rng.range(0.9, 1.4),
            rng.range(1.4, 2.2),
            rng.range(0.6, 0.95),
            [0.98, rng.range(0.42, 0.56), 0.10],
            0.85,
        );
        puff.drag = 1.6;
        puff.rise = 1.6;
        puff.delay = rng.range(0.10, 0.32);
        puff.fade_exp = 1.4;
        puff.seed = rng.u32();
        puff.spin = rng.range(-1.0, 1.0);
        commands.spawn((
            puff,
            Transform::from_translation(
                pos + side * rng.range(-1.2, 1.2) + Vec3::Y * rng.range(-0.4, 0.6),
            ),
            Visibility::default(),
        ));
    }
    // Bola de humo: gris oscuro cálido (polvo de obra con hollín), nace
    // escalonada, sube, crece a 5-7 m y se disipa en ~3 s sin dejar mancha.
    for _ in 0..10 {
        let vel = rng.dir() * rng.range(0.7, 1.9)
            + back * rng.range(0.3, 0.9)
            + Vec3::Y * rng.range(1.2, 2.4);
        let grey = rng.range(0.27, 0.40);
        let mut puff = Puff::new(
            vel,
            rng.range(1.3, 2.1),
            rng.range(3.2, 4.8),
            rng.range(1.6, 2.5),
            [grey * 1.08, grey, grey * 0.90],
            0.44,
        );
        puff.drag = 0.55;
        puff.rise = 1.05;
        puff.delay = rng.range(0.0, 0.42);
        puff.fade_exp = 0.85;
        puff.seed = rng.u32();
        puff.spin = rng.range(-0.45, 0.45);
        commands.spawn((
            puff,
            Transform::from_translation(pos + Vec3::Y * rng.range(0.0, 1.0) + rng.dir() * 0.5),
            Visibility::default(),
        ));
    }
    // Humo claro de polvo mezclado, más ligero y rápido en irse.
    for _ in 0..6 {
        let vel = rng.dir() * rng.range(1.2, 2.6) + Vec3::Y * rng.range(0.8, 1.6);
        let grey = rng.range(0.58, 0.70);
        let mut puff = Puff::new(
            vel,
            rng.range(1.4, 2.2),
            rng.range(3.0, 4.4),
            rng.range(1.9, 2.7),
            [grey, grey * 0.96, grey * 0.90],
            0.45,
        );
        puff.drag = 0.8;
        puff.rise = 0.6;
        puff.delay = rng.range(0.05, 0.3);
        puff.fade_exp = 0.95;
        puff.seed = rng.u32();
        puff.spin = rng.range(-0.5, 0.5);
        commands.spawn((
            puff,
            Transform::from_translation(pos + Vec3::Y * rng.range(0.0, 0.8)),
            Visibility::default(),
        ));
    }
    // Onda visible: dos anillos de polvo por el suelo, el segundo detrás.
    for (delay, life, radius, alpha) in [(0.0, 0.9, 16.0, 0.72), (0.14, 1.05, 12.0, 0.5)] {
        commands.spawn((
            Shockwave::new(delay, life, radius, alpha, [0.60, 0.52, 0.42]),
            Transform::from_translation(crate::ground::on_ground(pos, 0.14))
                .with_rotation(crate::ground::tilt(pos) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            Visibility::default(),
        ));
    }
    // Polvo radial pegado al suelo, alejándose del impacto.
    for i in 0..18 {
        let a = i as f32 / 18.0 * std::f32::consts::TAU + rng.range(-0.14, 0.14);
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let (mut puff, tf) = Puff::dust(
            crate::ground::on_ground(pos + dir * 0.9, 0.5),
            dir * rng.range(4.5, 7.5) + Vec3::Y * 0.35,
            rng.range(1.6, 2.4),
            [0.68, 0.59, 0.48],
        );
        puff.life = rng.range(1.8, 2.6);
        puff.alpha = 0.55;
        puff.grow = rng.range(3.0, 4.2);
        puff.delay = rng.range(0.0, 0.12);
        commands.spawn((puff, tf, Visibility::default()));
    }
    // Chispas y cascotes incandescentes.
    let (spark_mesh, spark_mats) = sparks.get(|| meshes.add(Cuboid::new(1.0, 1.0, 1.0)), materials);
    for _ in 0..44 {
        let vel = (rng.dir() + back * 0.85).normalize_or_zero() * rng.range(5.0, 16.0)
            + Vec3::Y * rng.range(1.0, 4.0);
        commands.spawn((
            Spark { vel, age: 0.0, life: rng.range(0.35, 1.1), width: rng.range(0.018, 0.045) },
            NoMarks,
            Mesh3d(spark_mesh.clone()),
            MeshMaterial3d(spark_mats[0].clone()),
            bevy::light::NotShadowCaster,
            Transform::from_translation(pos).with_scale(Vec3::ZERO),
            Visibility::default(),
        ));
    }
    commands.spawn((
        BlastLight {
            age: 0.0,
            peak: 1_400_000.0,
        },
        PointLight {
            color: Color::srgb(1.0, 0.60, 0.26),
            intensity: 1_400_000.0,
            range: 42.0,
            ..default()
        },
        Transform::from_translation(pos + Vec3::Y * 0.5),
    ));
}

/// Bala en una persona: salpicadura breve hacia fuera.
fn spawn_blood_fx(commands: &mut Commands, pos: Vec3, normal: Vec3) {
    for i in 0..4 {
        let side = Vec3::new((i as f32 * 2.4).cos(), 0.35, (i as f32 * 2.4).sin());
        let mut puff = Puff::new(normal * 0.9 + side * 0.5, 0.07, 1.6, 0.35, [0.30, 0.015, 0.01], 0.85);
        puff.seed = i;
        commands.spawn((puff, Transform::from_translation(pos + normal * 0.05), Visibility::default()));
    }
}

fn step_fx(
    time: Res<Time>,
    mut commands: Commands,
    assets: Res<SparkAssets>,
    mut sparks: Query<(Entity, &mut Spark, &mut Transform, &mut MeshMaterial3d<StandardMaterial>), Without<BlastLight>>,
    mut lights: Query<(Entity, &mut BlastLight, &mut PointLight)>,
) {
    let dt = time.delta_secs();
    for (e, mut spark, mut t, mut mat) in &mut sparks {
        spark.age += dt;
        if spark.age > spark.life {
            commands.entity(e).despawn();
            continue;
        }
        spark.vel.y -= 9.8 * dt;
        spark.vel *= (-0.9 * dt).exp();
        t.translation += spark.vel * dt;
        let floor = crate::ground::ground(t.translation) + 0.03;
        if t.translation.y < floor {
            t.translation.y = floor;
            spark.vel *= Vec3::new(0.6, -0.35, 0.6);
        }
        // Trazo a lo largo de la velocidad, más corto cuanto más despacio.
        let u = spark.age / spark.life;
        let w = spark.width * (1.0 - 0.6 * u);
        t.scale = Vec3::new(w, w, (spark.vel.length() * 0.034).clamp(w, 0.55));
        if let Ok(dir) = Dir3::new(spark.vel) {
            t.rotation = Quat::from_rotation_arc(Vec3::Z, *dir);
        }
        if let Some((_, mats)) = &assets.0 {
            let now = &mats[((u * 4.0) as usize).min(3)];
            if mat.0 != *now {
                mat.0 = now.clone();
            }
        }
    }
    for (e, mut light, mut point) in &mut lights {
        light.age += dt;
        point.intensity = (light.peak * (1.0 - light.age / 0.55)).max(0.0);
        if light.age > 0.55 {
            commands.entity(e).despawn();
        }
    }
}

/// Medición de la demo (`OC_WEAPON_DEMO`): coste de fotograma durante la
/// explosión y el colapso (5–11 s), con recuento de escombros/partículas.
/// Con `OC_NO_VSYNC=1` cierra al terminar: es la vía de bench declarada.
#[allow(clippy::too_many_arguments)]
fn demo_stats(
    time: Res<Time>,
    mut samples: Local<Vec<f32>>,
    mut done: Local<bool>,
    debris: Query<(), With<city_stream::Debris>>,
    puffs: Query<(), With<Puff>>,
    mut exit: MessageWriter<AppExit>,
) {
    if !demo_enabled() || *done {
        return;
    }
    let t = time.elapsed_secs();
    if (5.0..11.0).contains(&t) {
        samples.push(time.delta_secs() * 1000.0);
    }
    if t >= 11.0 && !samples.is_empty() {
        *done = true;
        let mut sorted = samples.clone();
        sorted.sort_by(f32::total_cmp);
        let mean = sorted.iter().sum::<f32>() / sorted.len() as f32;
        let p99 = sorted[((sorted.len() as f32 * 0.99).ceil() as usize).clamp(1, sorted.len()) - 1];
        info!(
            "demo destrucción: {} fotogramas, media {:.2} ms, p99 {:.2} ms, máx {:.2} ms, {} escombros, {} partículas",
            sorted.len(),
            mean,
            p99,
            sorted.last().copied().unwrap_or(0.0),
            debris.iter().count(),
            puffs.iter().count()
        );
        if std::env::var_os("OC_NO_VSYNC").is_some() {
            exit.write(AppExit::Success);
        }
    }
}

/// Huesos del brazo de un lado del esqueleto Rocketbox (Bip01).
struct ArmBones {
    upper: Entity,
    forearm: Entity,
    hand: Entity,
    /// Falanges por dedo (pulgar, índice, medio, anular, meñique).
    fingers: [[Entity; 3]; 5],
}

/// Cuerpo con la postura de este mismo fotograma, visto desde sus pies: la
/// animación ya ha movido los huesos, pero sus sitios en el mundo aún son los
/// del fotograma anterior, y corriendo la mano se mueve varios centímetros.
struct Body {
    arms: [ArmBones; 2],
    at: HashMap<Entity, GlobalTransform>,
    pelvis: Vec3,
    /// Hueso de media espalda, para girar o echar atrás el pecho.
    spine: Option<Entity>,
}

impl Body {
    /// Se repite cada fotograma: un cambio de LOD recrea la escena y las
    /// entidades de hueso cambian. `feet` es la altura de los pies en `root` y
    /// `turn` lo que hay que girarlo para que mire a −Z.
    fn read(
        root: Entity,
        (feet, turn): (f32, Quat),
        children: &Query<&Children>,
        names: &Query<&Name>,
        transforms: &Query<&mut Transform, Without<PlayerVisualRoot>>,
    ) -> Option<Self> {
        let mut by_name: HashMap<&str, Entity> = HashMap::new();
        let mut at: HashMap<Entity, GlobalTransform> = HashMap::new();
        let mut stack = vec![(root, GlobalTransform::from(Transform::from_translation(Vec3::NEG_Y * feet).with_rotation(turn)))];
        while let Some((e, here)) = stack.pop() {
            if let Ok(name) = names.get(e) {
                by_name.insert(name.as_str(), e);
            }
            at.insert(e, here);
            for &kid in children.get(e).into_iter().flatten() {
                if let Ok(own) = transforms.get(kid) {
                    stack.push((kid, here * *own));
                }
            }
        }
        let mut arms = Vec::new();
        for side in ["R", "L"] {
            let get = |n: String| by_name.get(n.as_str()).copied();
            let mut fingers = [[Entity::PLACEHOLDER; 3]; 5];
            for (f, row) in fingers.iter_mut().enumerate() {
                for (j, slot) in row.iter_mut().enumerate() {
                    let suffix = if j == 0 { format!("{f}") } else { format!("{f}{j}") };
                    *slot = get(format!("Bip01 {side} Finger{suffix}"))?;
                }
            }
            arms.push(ArmBones {
                upper: get(format!("Bip01 {side} UpperArm"))?,
                forearm: get(format!("Bip01 {side} Forearm"))?,
                hand: get(format!("Bip01 {side} Hand"))?,
                fingers,
            });
        }
        let pelvis = at[by_name.get("Bip01 Pelvis")?].translation();
        let spine = by_name.get("Bip01 Spine1").copied();
        Some(Self { arms: arms.try_into().ok()?, at, pelvis, spine })
    }

    fn spot(&self, bone: Entity) -> Vec3 {
        self.at[&bone].translation()
    }

    /// Hacia dónde apuntan los nudillos y hacia dónde queda el índice.
    fn hand(&self, side: usize) -> (Vec3, Vec3) {
        let arm = &self.arms[side];
        let way = self.spot(arm.fingers[2][0]) - self.spot(arm.hand);
        let up = self.spot(arm.fingers[1][0]) - self.spot(arm.fingers[4][0]);
        (way.normalize_or(Vec3::NEG_Z), up.normalize_or(Vec3::Y))
    }

    /// Punto medio entre los hombros.
    fn between_shoulders(&self) -> Vec3 {
        (self.spot(self.arms[0].upper) + self.spot(self.arms[1].upper)) / 2.0
    }

    /// Cuánto se han movido y girado los hombros respecto a quien está de pie:
    /// se tuercen a cada zancada y van por delante de la cadera al correr.
    /// `follow` es cuánto de esa torsión interesa (0 a 1).
    fn chest(&self, follow: f32) -> (Vec3, Quat) {
        let middle = self.between_shoulders();
        let across = self.spot(self.arms[0].upper) - self.spot(self.arms[1].upper);
        let spine = middle - self.pelvis;
        let twist = (-across.z).atan2(across.x).clamp(-0.7, 0.7);
        let lean = spine.z.atan2(spine.y).clamp(-0.6, 0.6);
        (middle, Quat::from_rotation_x(lean) * Quat::from_rotation_y(twist * follow))
    }
}

/// Giro que lleva el frente (−Z) hacia `way` con el lado de arriba (Y) hacia `up`.
fn facing(way: Vec3, up: Vec3) -> Quat {
    Transform::default().looking_to(way, up).rotation
}

/// Sitio y giro del arma cuando no se apunta, para quien corre `run` (0 a 1).
/// Las largas van pegadas al pecho y se mueven con él; la pistola, al correr,
/// va en la mano que bracea.
fn carried(grip: &mut GripState, body: &Body, run: f32, dt: f32) -> (Vec3, Quat) {
    let kind = grip.kind;
    let (_, pos, rot) = kind.pose(grip.paunch);
    let (run_pos, run_rot) = kind.running(grip.paunch);
    // El lanzacohetes descansa en un hombro y sigue mirando al frente; lo que
    // va entre las dos manos gira con el pecho.
    let (from, rest, turn) = if kind == WeaponKind::Launcher {
        (body.spot(body.arms[0].upper), SHOULDER, body.chest(0.3).1)
    } else {
        let (middle, turn) = body.chest(0.8);
        (middle, SHOULDER.with_x(0.0), turn)
    };
    let pos = from + turn * (pos.lerp(run_pos, run) - rest);
    let rot = turn * rot.slerp(run_rot, run);
    // Sin el temblor de un fotograma a otro, pero al compás de los pasos: el
    // peso del arma la retrasa un poco.
    let k = 1.0 - (-dt * 26.0).exp();
    let (pos, rot) = grip.carry.map_or((pos, rot), |(p, r)| (p.lerp(pos, k), r.slerp(rot, k)));
    grip.carry = Some((pos, rot));
    grip.loose = if kind == WeaponKind::Pistol { run * (1.0 - grip.aim_spring.value) } else { 0.0 };
    let (way, up) = body.hand(0);
    // El arma respecto a la mano es la inversa de la mano respecto al arma.
    let in_hand = facing(way, up) * facing(kind.hand_dirs()[0], kind.hand_ups()[0]).inverse();
    let at = body.spot(body.arms[0].hand) + way * PALM - in_hand * kind.grips()[0];
    (pos.lerp(at, grip.loose), rot.slerp(in_hand, grip.loose))
}

/// Coloca el arma del jugador y lleva sus manos a ella, sobre la postura que
/// acaba de poner la animación.
#[allow(clippy::too_many_arguments)]
fn apply_grips(
    mut grip: ResMut<GripState>,
    driving: Res<Driving>,
    visual: Query<(Entity, &crate::figures::RocketboxAvatar), With<PlayerVisualRoot>>,
    weapons: Query<(Entity, &WeaponGroup)>,
    children: Query<&Children>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform, Without<PlayerVisualRoot>>,
    time: Res<Time>,
    mut debug_frame: Local<u32>,
    mut shots: MessageReader<ShotFired>,
    mut kick_springs: Local<(city_feel::FloatSpring, city_feel::FloatSpring)>,
) {
    *debug_frame += 1;
    if driving.0.is_some() || grip.grip_weight <= 0.01 {
        return;
    }
    let Ok((root, avatar)) = visual.single() else { return };
    let Some(body) = Body::read(root, (0.0, Quat::IDENTITY), &children, &names, &transforms) else {
        return;
    };
    let dt = time.delta_secs().min(0.05);
    let away = (body.spot(body.arms[0].upper) - SHOULDER).with_x(0.0).clamp(Vec3::splat(-0.4), Vec3::splat(0.4));
    // Al apuntar el arma no se tuerce con el pecho: solo sigue al hombro.
    grip.sway = grip.sway.lerp(away, 1.0 - (-dt * 22.0).exp());
    let (carry_pos, carry_rot) = carried(&mut grip, &body, avatar.running(), dt);
    let (kind, w) = (grip.kind, grip.aim_spring.value);
    let pos = carry_pos.lerp(kind.aimed(grip.paunch, grip.pitch) + grip.sway, w);
    let rot = carry_rot.slerp(Quat::from_rotation_x(grip.pitch), w);
    // Muelles de game feel en el arma (y las manos por IK): empuje hacia atrás (+Z local) y subida de boca.
    for s in shots.read() {
        if s.from.is_some() {
            continue;
        }
        let (dz, dp) = match s.kind {
            WeaponKind::Pistol => (0.055, 0.075),
            WeaponKind::Rifle => (0.03, 0.045),
            WeaponKind::Launcher => (0.13, 0.15),
            WeaponKind::Sniper => (0.06, 0.09),
        };
        kick_springs.0.impulse(dz * std::f32::consts::TAU * 9.0);
        kick_springs.1.impulse(dp * std::f32::consts::TAU * 9.0);
    }
    let dz = kick_springs.0.step(0.0, 9.0, 0.42, dt);
    let dp = kick_springs.1.step(0.0, 9.0, 0.42, dt);
    let (pos, rot) = (pos + rot * Vec3::Z * dz, rot * Quat::from_rotation_x(dp));
    grip.hold(pos, rot);
    for (e, group) in &weapons {
        if group.0 == kind
            && let Ok(mut t) = transforms.get_mut(e)
        {
            (t.translation, t.rotation) = (pos, rot);
        }
    }
    let shown = grip.grip_weight;
    if grip.stowed {
        grip.grip_weight = 0.0;
    }
    pose_arms(&grip, &body, &parents, &mut transforms, *debug_frame == 240);
    grip.grip_weight = shown;
}

/// Pistola de los agentes: en la mano con la boca baja y, si toca, apuntando
/// al frente. Usa los mismos agarres que el jugador.
#[derive(Component)]
pub struct Sidearm {
    pub drawn: bool,
    pub aim: bool,
    /// Hacia arriba o hacia abajo al apuntar (rad).
    pub pitch: f32,
    /// Retroceso del último tiro (1 recién hecho, 0 pasado).
    recoil: f32,
    /// Altura de los pies respecto al origen del agente (m).
    feet_y: f32,
    grip: GripState,
    group: Option<Entity>,
}

impl Sidearm {
    pub fn new(feet_y: f32, paunch: f32) -> Self {
        let grip = GripState { kind: WeaponKind::Pistol, aim_spring: FloatSpring::new(0.0), grip_weight: 0.0, grips: [Vec3::ZERO; 2], hand_dirs: [Vec3::NEG_Z; 2], hand_ups: [Vec3::Y; 2], loose: 0.0, carry: None, pitch: 0.0, paunch, sway: Vec3::ZERO, tip: Vec3::ZERO, demo: false, unarmed: false, stowed: false, open: false };
        Self { drawn: false, aim: false, pitch: 0.0, recoil: 0.0, feet_y, grip, group: None }
    }
    /// Para las pruebas.
    pub fn aiming(feet_y: f32) -> Self {
        let mut arm = Self::new(feet_y, 0.0);
        (arm.drawn, arm.aim) = (true, true);
        arm.grip.aim_spring.set(1.0);
        arm
    }
    /// Con el arma ya levantada.
    pub fn raised(&self) -> bool {
        self.aim && self.grip.aim_spring.value > 0.9
    }
    pub fn kick(&mut self) {
        self.recoil = 1.0;
    }
    /// Boca del arma de un agente que apunta desde `at`.
    pub fn muzzle(&self, at: &Transform) -> Vec3 {
        let kind = WeaponKind::Pistol;
        let hand = kind.pose(self.grip.paunch).0 + Vec3::Y * self.feet_y;
        at.transform_point(hand + Quat::from_rotation_x(self.pitch) * kind.ballistics().0)
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn hold_sidearms(
    time: Res<Time>,
    mut commands: Commands,
    assets: Option<Res<AssetServer>>,
    mut agents: Query<(Entity, &mut Sidearm, Option<&crate::figures::RocketboxAvatar>, Has<crate::driving::KnockedDown>), Without<PlayerVisualRoot>>,
    children: Query<&Children>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform, Without<PlayerVisualRoot>>,
) {
    let Some(assets) = assets else { return };
    let dt = time.delta_secs().min(0.05);
    let kind = WeaponKind::Pistol;
    for (e, mut arm, avatar, down) in &mut agents {
        let held = arm.drawn && !down;
        let ease = |now: f32, to: f32, k: f32| now + (to - now) * (1.0 - (-dt * k).exp());
        arm.grip.grip_weight = if down { 0.0 } else { ease(arm.grip.grip_weight, held as u8 as f32, 6.0) };
        let aim_target = (held && arm.aim) as u8 as f32;
        arm.grip.aim_spring.step(aim_target, AIM_SPRING_HZ, AIM_SPRING_DAMPING, dt);
        let group = match arm.group {
            Some(g) => g,
            None if held => {
                let (file, scale, offset, yaw) = kind.model();
                let scene = assets.load(GltfAssetLabel::Scene(0).from_asset(format!("quaternius/{file}.glb")));
                let g = commands
                    .spawn((Name::new("pistola del agente"), Transform::default(), Visibility::Hidden, ChildOf(e)))
                    .with_child((WorldAssetRoot(scene), Transform::from_translation(offset).with_rotation(Quat::from_rotation_y(yaw)).with_scale(scale), Visibility::default()))
                    .id();
                arm.group = Some(g);
                continue;
            }
            None => continue,
        };
        let shown = arm.grip.grip_weight > 0.35;
        commands.entity(group).insert(if shown { Visibility::Inherited } else { Visibility::Hidden });
        arm.recoil *= (-dt * 11.0).exp();
        if arm.grip.grip_weight < 0.02 {
            arm.grip.carry = None;
            continue;
        }
        let Some(body) = Body::read(e, (arm.feet_y, Quat::IDENTITY), &children, &names, &transforms) else { continue };
        let w = arm.grip.aim_spring.value;
        // Con los hombros: quien corre va echado hacia delante, y quien es bajo
        // los tiene más abajo. Si no, la pistola le quedaría contra la cara.
        let middle = body.between_shoulders();
        let mut aim_pos = kind.pose(arm.grip.paunch).0;
        aim_pos.z += middle.z.clamp(-0.4, 0.0);
        aim_pos.y += (middle.y + 0.04 - aim_pos.y).clamp(-0.3, 0.0);
        let run = avatar.map_or(0.0, |avatar| avatar.running());
        let (carry_pos, carry_rot) = carried(&mut arm.grip, &body, run, dt);
        let pos = carry_pos.lerp(aim_pos, w);
        let rot = carry_rot.slerp(Quat::from_rotation_x(arm.pitch + 0.22 * arm.recoil), w);
        if let Ok(mut t) = transforms.get_mut(group) {
            *t = Transform::from_translation(pos + Vec3::Y * arm.feet_y).with_rotation(rot);
        }
        arm.grip.hold(pos, rot);
        pose_arms(&arm.grip, &body, &parents, &mut transforms, false);
    }
}

/// Lleva las dos manos a sitios fijos, como el aro de un volante. De cada una,
/// la derecha primero: el sitio, hacia dónde van los nudillos y hacia dónde
/// queda el índice, vistos desde la raíz del modelo.
pub fn hold_fixed(
    root: Entity,
    hands: [[Vec3; 3]; 2],
    paunch: f32,
    children: &Query<&Children>,
    names: &Query<&Name>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform, Without<PlayerVisualRoot>>,
) {
    let Some(body) = Body::read(root, (0.0, Quat::IDENTITY), children, names, transforms) else { return };
    let mut grip = Sidearm::new(0.0, paunch).grip;
    grip.kind = WeaponKind::Rifle;
    grip.grip_weight = 1.0;
    grip.grips = hands.map(|h| h[0]);
    grip.hand_dirs = hands.map(|h| h[1]);
    grip.hand_ups = hands.map(|h| h[2]);
    pose_arms(&grip, &body, parents, transforms, false);
}

/// Sitio, dirección de los nudillos y dirección del índice de cada mano (la derecha primero).
pub type Hands = [[Vec3; 3]; 2];

/// Mueve los brazos de quien sea sobre la postura animada: puños, manos arriba. `chest` es lo que
/// gira el pecho hacia un lado y lo que se echa atrás (rad); `hands` recibe el punto medio entre
/// los hombros, con la persona mirando a −Z y los pies en el origen.
#[allow(clippy::too_many_arguments)]
pub fn move_arms(
    root: Entity,
    base: (f32, Quat),
    hands: impl Fn(Vec3) -> Hands,
    (open, weight): (bool, f32),
    chest: Vec2,
    paunch: f32,
    children: &Query<&Children>,
    names: &Query<&Name>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform, Without<PlayerVisualRoot>>,
) {
    let Some(mut body) = Body::read(root, base, children, names, transforms) else { return };
    if chest.length_squared() > 1e-4
        && let Some(spine) = body.spine
        && let Some(above) = parents.get(spine).ok().and_then(|p| body.at.get(&p.parent()))
    {
        let turned = Quat::from_rotation_y(chest.x) * Quat::from_rotation_x(chest.y) * body.at[&spine].rotation();
        if let Ok(mut t) = transforms.get_mut(spine) {
            t.rotation = above.rotation().inverse() * turned;
        }
        let Some(moved) = Body::read(root, base, children, names, transforms) else { return };
        body = moved;
    }
    if weight < 0.01 {
        return;
    }
    let hands = hands(body.between_shoulders());
    let mut grip = Sidearm::new(0.0, paunch).grip;
    grip.kind = WeaponKind::Rifle;
    grip.grip_weight = weight;
    grip.open = open;
    grip.grips = hands.map(|h| h[0]);
    grip.hand_dirs = hands.map(|h| h[1].normalize_or(Vec3::NEG_Z));
    grip.hand_ups = hands.map(|h| h[2].normalize_or(Vec3::Y));
    pose_arms(&grip, &body, parents, transforms, false);
}

/// De la muñeca a la palma (m): el arma se agarra con el puño, no con la muñeca.
const PALM: f32 = 0.08;

/// Lo que gira `turn` alrededor de `axis` (rad, de −π a π).
fn twist_about(turn: Quat, axis: Vec3) -> f32 {
    let half = turn.xyz().dot(axis).atan2(turn.w);
    (half * 2.0 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Con más barriga que esto (m) no se cruza el brazo por delante para sujetar
/// una pistola bajada.
const REACH_AROUND: f32 = 0.05;

/// Lo más que se adelanta el hombro izquierdo al cruzar el brazo (rad).
const SHOULDER_SWING: f32 = 0.4;

/// Lleva los brazos a los agarres: doblar codo y hombro, orientar la mano y
/// cerrar los dedos, sobre la postura animada y con el peso de agarre.
fn pose_arms(
    grip: &GripState,
    body: &Body,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform, Without<PlayerVisualRoot>>,
    report: bool,
) {
    let globals = &body.at;
    let both = grip.grip_weight.clamp(0.0, 1.0);
    let one_handed = match grip.kind {
        // Sobre el hombro basta una mano para que no se caiga.
        WeaponKind::Launcher => true,
        WeaponKind::Pistol => grip.paunch > REACH_AROUND,
        WeaponKind::Rifle | WeaponKind::Sniper => false,
    };
    let hold = [both, if one_handed { both * grip.aim_spring.value } else { both * (1.0 - grip.loose) }];

    // Primera pasada inmutable: geometría actual y rotaciones deseadas.
    struct Solved {
        upper: Entity,
        forearm: Entity,
        hand: Entity,
        upper_local: Quat,
        forearm_local: Quat,
        hand_local: Quat,
        fingers: [[Entity; 3]; 5],
    }
    let mut solved = Vec::new();
    let mut shoulders = Vec::new();
    for (i, arm) in body.arms.iter().enumerate() {
        let (Some(s_gt), Some(e_gt), Some(w_gt)) = (
            globals.get(&arm.upper),
            globals.get(&arm.forearm),
            globals.get(&arm.hand),
        ) else {
            return;
        };
        let mut shoulder = s_gt.translation();
        let elbow = e_gt.translation();
        let wrist = w_gt.translation();
        let upper_dir_now = elbow - shoulder;
        let l1 = shoulder.distance(elbow).max(0.05);
        let l2 = elbow.distance(wrist).max(0.05);
        let mut target = grip.grips[i];
        target -= grip.hand_dirs[i] * PALM;
        // El brazo izquierdo cruza por delante del pecho: el hombro lo
        // acompaña, o la manga se hunde en el torso.
        let clavicle = parents.get(arm.upper).ok().map(|c| c.parent());
        let mut parent_world = clavicle.and_then(|c| globals.get(&c)).map_or(Quat::IDENTITY, |g| g.rotation());
        if i == 1
            && let Some(c) = clavicle
            && let Some(chest) = parents.get(c).ok().and_then(|p| globals.get(&p.parent())).map(|g| g.rotation())
            && let (Some(joint), Ok(rest), Ok(arm_rest)) = (globals.get(&c), transforms.get(c), transforms.get(arm.upper))
        {
            let joint = joint.translation();
            let now = chest * rest.rotation;
            let (axis, angle) = Quat::from_rotation_arc((now * arm_rest.translation).normalize_or(Vec3::X), (target - joint).normalize_or(Vec3::X)).to_axis_angle();
            parent_world = Quat::from_axis_angle(axis, (angle * 0.35).min(SHOULDER_SWING)) * now;
            shoulder = joint + parent_world * arm_rest.translation;
            shoulders.push((c, chest.inverse() * parent_world));
        }
        // Objetivo inalcanzable: se acerca al límite del brazo en vez de
        // estirar el hueso o doblar el codo al revés.
        let to_target = target - shoulder;
        let max_reach = (l1 + l2) * 0.985;
        if to_target.length() > max_reach {
            target = shoulder + to_target.normalize_or_zero() * max_reach;
        }
        if report && std::env::var_os("OC_GRIP_DEBUG").is_some() {
            info!(
                "agarre {}: hombro {:?} objetivo {:?} distancia {:.3} alcance {:.3}",
                if i == 0 { "R" } else { "L" },
                shoulder,
                target,
                shoulder.distance(target),
                l1 + l2
            );
        }
        // Codo por ley de cosenos con polo hacia abajo/fuera/atrás.
        let pole_local = if i == 0 {
            Vec3::new(0.35, -1.0, 0.35)
        } else if grip.kind == WeaponKind::Launcher {
            // Por delante del pecho, no a través de él.
            Vec3::new(-0.45, -0.9, -0.55)
        } else {
            Vec3::new(-0.35, -1.0, 0.35)
        };
        // Los codos, por fuera de la barriga.
        let pole_local = pole_local + Vec3::X * pole_local.x.signum() * grip.paunch * 8.0;
        // Con la mano suelta, el codo se queda donde lo lleva la zancada.
        let own = elbow - (shoulder + wrist) / 2.0;
        let pole = if i == 0 { pole_local.normalize().lerp(own.normalize_or_zero(), grip.loose) } else { pole_local };
        let axis = (target - shoulder).normalize_or_zero();
        let d = shoulder.distance(target).clamp(0.05, max_reach);
        let a = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
        let h = (l1 * l1 - a * a).max(0.0).sqrt();
        let bend = (pole - axis * pole.dot(axis)).normalize_or_zero();
        let elbow_target = shoulder + axis * a + bend * h;

        // Rotaciones mundo deseadas por arco desde la dirección actual.
        let arc = |from: Vec3, to: Vec3| {
            Quat::from_rotation_arc(from.normalize_or_zero(), to.normalize_or_zero())
        };
        let q1 = arc(upper_dir_now, elbow_target - shoulder);
        let upper_world = q1 * s_gt.rotation();
        let forearm_dir_now = q1 * (wrist - elbow);
        let q2 = arc(forearm_dir_now, target - elbow_target);
        let forearm_world = q2 * q1 * e_gt.rotation();
        // Mano: nudillos hacia la dirección del agarre e índice arriba. El
        // antebrazo acompaña la mitad del giro, o la muñeca se estrangula.
        let (way, up) = body.hand(i);
        let hand_now = q2 * q1 * facing(way, up);
        let hand_want = facing(grip.hand_dirs[i], grip.hand_ups[i]);
        let hand_world = hand_want * hand_now.inverse() * q2 * q1 * w_gt.rotation();
        let bone = (target - elbow_target).normalize_or(Vec3::NEG_Z);
        let roll = twist_about(hand_want * hand_now.inverse(), bone);
        let forearm_world = Quat::from_axis_angle(bone, roll * 0.5) * forearm_world;

        // A locales: padre mundo⁻¹ · deseada mundo. El padre del brazo es
        // la clavícula; el del antebrazo/mano, el hueso previo ya resuelto.
        solved.push(Solved {
            upper: arm.upper,
            forearm: arm.forearm,
            hand: arm.hand,
            upper_local: parent_world.inverse() * upper_world,
            forearm_local: upper_world.inverse() * forearm_world,
            hand_local: forearm_world.inverse() * hand_world,
            fingers: arm.fingers,
        });
    }

    // Segunda pasada: mezcla pose animada → agarre y curl de dedos.
    for (e, want) in shoulders {
        if let Ok(mut t) = transforms.get_mut(e) {
            t.rotation = t.rotation.slerp(want, hold[1]);
        }
    }
    for (i, s) in solved.iter().enumerate() {
        let w = hold[i];
        for (entity, want) in [
            (s.upper, s.upper_local),
            (s.forearm, s.forearm_local),
            (s.hand, s.hand_local),
        ] {
            if let Ok(mut t) = transforms.get_mut(entity) {
                t.rotation = t.rotation.slerp(want, w);
            }
        }
        // Curl propio por dedo/falange: empuñadura cerrada, índice del
        // gatillo más abierto en la mano derecha, pulgar envolviendo.
        for (f, row) in s.fingers.iter().enumerate() {
            let angles: [f32; 3] = match (i, f) {
                (_, 0) => [0.45, 0.55, 0.35],
                (0, 1) => [0.30, 0.50, 0.35],
                _ => [0.95, 1.15, 0.75],
            };
            for (j, &entity) in row.iter().enumerate() {
                if let Ok(mut t) = transforms.get_mut(entity) {
                    t.rotation = t.rotation * Quat::from_rotation_z(angles[j] * if grip.open { 0.12 } else { 1.0 } * w);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_can_choose_its_target() {
        assert_eq!(parse_demo("1"), (DEMO_TARGET, 4.0, 5.0));
        assert_eq!(parse_demo("400,9.5,220;8;11.5"), (Vec3::new(400.0, 9.5, 220.0), 8.0, 11.5));
    }

    #[test]
    fn weapons_stay_in_front_of_a_big_belly() {
        for kind in [WeaponKind::Rifle, WeaponKind::Pistol] {
            let (slim, fat) = (kind.pose(0.0).1, kind.pose(0.1).1);
            assert!(fat.z < slim.z - 0.1 && fat.xy() == slim.xy());
        }
    }

    #[test]
    fn long_weapons_turn_on_the_shoulder_away_from_the_head() {
        for kind in [WeaponKind::Launcher, WeaponKind::Rifle] {
            let rest = SHOULDER + Vec3::new(0.04, 0.09, 0.0);
            let reach = kind.aimed(0.0, 0.0).distance(rest);
            for pitch in [-1.2, -0.5, 0.0, 0.5, 0.9] {
                let at = kind.aimed(0.0, pitch);
                assert!((at.distance(rest) - reach).abs() < 1e-5);
                // La cabeza ocupa 11 cm a cada lado.
                assert!(at.x > 0.12);
            }
        }
    }

    /// Alguien de pie con los brazos doblados, los hombros torcidos `twist` y la
    /// mano derecha en `hand`.
    fn body(twist: f32, hand: Vec3) -> Body {
        let mut at = HashMap::new();
        let mut next = 0;
        let mut bone = |place: Vec3| {
            next += 1;
            let e = Entity::from_raw_u32(next).unwrap();
            at.insert(e, GlobalTransform::from_translation(place));
            e
        };
        let turn = Quat::from_rotation_y(twist);
        let arms = [1.0, -1.0].map(|side| {
            let upper = Vec3::Y * SHOULDER.y + turn * Vec3::new(0.18 * side, 0.0, 0.0);
            let wrist = if side > 0.0 { hand } else { Vec3::new(-0.2, 1.1, -0.2) };
            ArmBones {
                upper: bone(upper),
                forearm: bone((upper + wrist) / 2.0 + Vec3::Z * 0.1),
                hand: bone(wrist),
                // Nudillos por delante de la muñeca, del índice al meñique.
                fingers: std::array::from_fn(|f| std::array::from_fn(|j| bone(wrist + Vec3::new(0.0, 0.02 * (2.0 - f as f32), -0.09 - 0.03 * j as f32)))),
            }
        });
        Body { arms, at, pelvis: Vec3::Y * 0.93, spine: None }
    }

    fn holding(kind: WeaponKind) -> GripState {
        GripState { kind, ..Sidearm::new(0.0, 0.0).grip }
    }

    #[test]
    fn a_runner_swings_the_pistol_in_the_fist() {
        for hand in [Vec3::new(0.25, 1.2, -0.3), Vec3::new(0.3, 0.95, 0.2)] {
            let mut grip = holding(WeaponKind::Pistol);
            let (pos, rot) = carried(&mut grip, &body(0.0, hand), 1.0, 0.016);
            grip.hold(pos, rot);
            assert_eq!(grip.loose, 1.0);
            let wrist = grip.grips[0] - grip.hand_dirs[0] * PALM;
            assert!(wrist.distance(hand) < 1e-4, "{wrist} {hand}");
            assert!((rot * Vec3::NEG_Z).z < -0.9, "apunta hacia donde los nudillos");
        }
    }

    #[test]
    fn long_weapons_move_with_the_shoulders_and_the_launcher_looks_ahead() {
        let hand = Vec3::new(0.25, 1.2, -0.3);
        let turned = |kind, twist| carried(&mut holding(kind), &body(twist, hand), 1.0, 0.016).1;
        let swing = |kind| turned(kind, 0.4).angle_between(turned(kind, 0.0));
        assert!(swing(WeaponKind::Rifle) > 0.25);
        assert!((0.05..0.2).contains(&swing(WeaponKind::Launcher)));
        // Las dos manos siguen en el rifle.
        let mut grip = holding(WeaponKind::Rifle);
        carried(&mut grip, &body(0.4, hand), 1.0, 0.016);
        assert_eq!(grip.loose, 0.0);
    }

    #[test]
    fn twist_is_measured_around_one_axis() {
        for angle in [-2.0, -0.4, 0.0, 1.5] {
            assert!((twist_about(Quat::from_rotation_z(angle), Vec3::Z) - angle).abs() < 1e-5);
            assert!(twist_about(Quat::from_rotation_x(angle), Vec3::Z).abs() < 1e-5);
        }
    }

    #[test]
    fn aiming_follows_a_spring_curve_and_settles() {
        let dt = 1.0 / 60.0;
        let mut aim = FloatSpring::new(0.0);
        let mut max = 0.0_f32;
        for _ in 0..60 {
            max = max.max(aim.step(1.0, AIM_SPRING_HZ, AIM_SPRING_DAMPING, dt));
        }
        assert!(max > 1.01, "el apuntado se pasa un poco del objetivo: {max}");
        assert!((aim.value - 1.0).abs() < 0.01, "y se asienta: {}", aim.value);
        let mut min = 2.0_f32;
        for _ in 0..60 {
            min = min.min(aim.step(0.0, AIM_SPRING_HZ, AIM_SPRING_DAMPING, dt));
        }
        assert!(min < -0.01, "al soltar también rebota un poco: {min}");
        assert!(aim.value.abs() < 0.01, "y vuelve al reposo: {}", aim.value);
    }

    #[test]
    fn sniper_reuses_rifle_mount_and_carries_the_scope() {
        let spec = WeaponKind::Sniper.scope_spec().expect("el francotirador lleva mira");
        assert!(spec.uses_scope && spec.variable_zoom);
        assert!((spec.wide_fov_deg - 60.0).abs() < 1e-4);
        assert!((spec.narrow_fov_deg - 28.0).abs() < 1e-4);
        for kind in [WeaponKind::Launcher, WeaponKind::Rifle, WeaponKind::Pistol] {
            assert!(kind.scope_spec().is_none(), "{kind:?} no lleva visor");
        }
        assert_eq!(WeaponKind::from_name("sniper"), Some(WeaponKind::Sniper));
        assert_eq!(WeaponKind::from_name("francotirador"), Some(WeaponKind::Sniper));
        assert_eq!(WeaponKind::Sniper.name(), "sniper");
        assert_eq!(WeaponKind::Sniper.short_label(), "Francotirador");
        assert_eq!(WeaponKind::Sniper.index(), 3);
        assert_eq!(WeaponKind::Sniper.magazine(), 5);
        assert!((WeaponKind::Sniper.reload_s() - 2.2).abs() < 1e-5);
        assert_eq!(WeaponKind::Sniper.bullet_damage(), Some(72.0));
        assert_eq!(WeaponKind::Sniper.model().0, WeaponKind::Rifle.model().0);
        assert_eq!(WeaponKind::Sniper.grips(), WeaponKind::Rifle.grips());
        assert_eq!(WeaponKind::Sniper.hand_dirs(), WeaponKind::Rifle.hand_dirs());
        assert_eq!(WeaponKind::Sniper.pose(0.0).0, WeaponKind::Rifle.pose(0.0).0);
        let (_, cadence, speed, gravity) = WeaponKind::Sniper.ballistics();
        assert!((cadence - 1.1).abs() < 1e-4 && speed > 500.0 && gravity < 1.0);
        // Al apuntar gira sobre el hombro como las demás armas largas.
        let rest = SHOULDER + Vec3::new(0.04, 0.09, 0.0);
        let reach = WeaponKind::Sniper.aimed(0.0, 0.0).distance(rest);
        for pitch in [-1.0, 0.0, 0.8] {
            let at = WeaponKind::Sniper.aimed(0.0, pitch);
            assert!((at.distance(rest) - reach).abs() < 1e-5 && at.x > 0.12);
        }
    }

    #[test]
    fn ammo_has_four_slots_and_sniper_starts_locked() {
        let start = Ammo::starting();
        assert_eq!(start.mag.len(), 4);
        assert_eq!(start.reserve.len(), 4);
        assert_eq!(start.owned.len(), 4);
        assert!(start.owned[WeaponKind::Pistol.index()]);
        assert!(!start.owned[WeaponKind::Sniper.index()]);
        assert_eq!(start.mag[WeaponKind::Sniper.index()], 0);
        let full = Ammo::default();
        assert!(full.owned[WeaponKind::Sniper.index()]);
        assert_eq!(full.mag[WeaponKind::Sniper.index()], 5);
        assert_eq!(full.reserve[WeaponKind::Sniper.index()], MAX_RESERVE);
        let mut bought = Ammo::starting();
        bought.give(WeaponKind::Sniper, 15);
        assert!(bought.owned[WeaponKind::Sniper.index()]);
        assert_eq!(
            bought.mag[WeaponKind::Sniper.index()] + bought.reserve[WeaponKind::Sniper.index()],
            15
        );
    }
}

/// Vida que quita cada bala; dentro de un coche la chapa para casi todo.
pub const DAMAGE: f32 = 8.0;

pub const DAMAGE_IN_CAR: f32 = 3.0;

/// Tiros hechos y acertados, para las pruebas.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct PoliceFire {
    pub shots: u32,
    pub hits: u32,
    pub last: Option<(Vec3, Vec3)>,
    pub wait_s: f32,
    pub seed: u32,
}

impl PoliceFire {
    /// Boca del arma y dirección de la bala que acaba de salir (para las fotos de prueba).
    pub fn just_shot(&self) -> Option<(Vec3, Vec3)> {
        self.last
    }
    /// Número entre 0 y 1; misma partida, mismos números.
    pub fn roll(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }
}
