//! Controlador de personaje en tercera persona con `bevy-tnua` 0.33.2 sobre Avian3D (documento 02 §4).
//!
//! Este módulo solo traduce la intención de movimiento ([`MoveIntent`]) a Tnua. La lectura de
//! teclado/ratón y la cámara pertenecen a `city_app` (documento 02 §3).

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_tnua::builtins::{TnuaBuiltinJump, TnuaBuiltinJumpConfig, TnuaBuiltinWalk, TnuaBuiltinWalkConfig};
use bevy_tnua::prelude::*;
use bevy_tnua_avian3d::prelude::*;

/// Capa de choque de setos y matas: los coches y las balas chocan con ellos, el personaje los
/// atraviesa.
pub const FOLIAGE: LayerMask = LayerMask(1 << 1);

/// Dimensiones del personaje (m). Provisionales (docs/DECISIONES_FASE1.md §4).
pub const CAPSULE_RADIUS_M: f32 = 0.3;
/// Longitud del tramo cilíndrico: altura total = 2·0,3 + 1,1 = 1,70 m.
pub const CAPSULE_SEGMENT_M: f32 = 1.1;
/// Altura del centro de la cápsula sobre el suelo. Margen bajo la cápsula: 1,0 − 0,85 = 0,15 m.
pub const FLOAT_HEIGHT_M: f32 = 1.0;
/// Velocidades (m/s). Provisionales.
pub const WALK_SPEED_MS: f32 = 1.5;
pub const RUN_SPEED_MS: f32 = 5.0;
pub const JUMP_HEIGHT_M: f32 = 0.8;

#[derive(TnuaScheme)]
#[scheme(basis = TnuaBuiltinWalk)]
pub enum CharacterScheme {
    Jump(TnuaBuiltinJump),
}

pub type CharacterController = TnuaController<CharacterScheme>;

/// ¿Pisa suelo? En una escalera también, aunque suba deprisa.
pub fn on_ground(ctrl: &CharacterController) -> bool {
    ctrl.is_airborne().is_ok_and(|air| !air)
}

/// Intención de movimiento del personaje, escrita por la capa de entrada.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct MoveIntent {
    /// Dirección horizontal en coordenadas de mundo (se normaliza).
    pub direction: Vec3,
    pub run: bool,
    pub jump: bool,
}

#[derive(Component, Debug, Default)]
pub struct PlayerCharacter;

/// Registra Tnua y su integración con Avian. Requiere `PhysicsPlugins`.
pub struct CharacterPlugin;

impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            TnuaControllerPlugin::<CharacterScheme>::new(FixedUpdate),
            TnuaAvian3dPlugin::new(FixedUpdate),
        ))
        .add_systems(FixedUpdate, feed_character.in_set(TnuaUserControlsSystems));
    }
}

/// Crea el personaje con los pies en `feet`.
pub fn spawn_player(commands: &mut Commands, configs: &mut Assets<CharacterSchemeConfig>, feet: Vec3) -> Entity {
    let config = configs.add(CharacterSchemeConfig {
        basis: TnuaBuiltinWalkConfig { speed: RUN_SPEED_MS, float_height: FLOAT_HEIGHT_M, ..default() },
        jump: TnuaBuiltinJumpConfig { height: JUMP_HEIGHT_M, ..default() },
    });
    commands
        .spawn((
            Name::new("player"),
            PlayerCharacter,
            MoveIntent::default(),
            Transform::from_translation(feet + Vec3::Y * FLOAT_HEIGHT_M),
            Visibility::default(),
            RigidBody::Dynamic,
            Collider::capsule(CAPSULE_RADIUS_M, CAPSULE_SEGMENT_M),
            TnuaController::<CharacterScheme>::default(),
            TnuaConfig::<CharacterScheme>(config),
            TnuaAvian3dSensorShape(Collider::cylinder(CAPSULE_RADIUS_M - 0.01, 0.0)),
            CollisionLayers::new(LayerMask::DEFAULT, !FOLIAGE),
            LockedAxes::new().lock_rotation_x().lock_rotation_z(),
        ))
        .id()
}

/// `desired_motion` en Tnua 0.33 es una fracción de `speed` (= velocidad de carrera).
fn feed_character(mut q: Query<(&MoveIntent, &mut TnuaController<CharacterScheme>)>) {
    for (intent, mut ctrl) in &mut q {
        ctrl.initiate_action_feeding();
        let dir = Vec3::new(intent.direction.x, 0.0, intent.direction.z).normalize_or_zero();
        let scale = if intent.run { 1.0 } else { WALK_SPEED_MS / RUN_SPEED_MS };
        ctrl.basis = TnuaBuiltinWalk { desired_motion: dir * scale, desired_forward: Dir3::new(dir).ok() };
        if intent.jump {
            ctrl.action(CharacterScheme::Jump(default()));
        }
    }
}
