//! Mira de francotirador en el juego: consume las reglas puras de `city_feel::scope`,
//! lee el apuntado/arma/cámara/ratón y cuelga [`RifleScope`] en la `MainCamera` mientras
//! la mira es visible.
//!
//! - [`update_scope`] (Update, después de `weapon::update_aiming` y antes de
//!   `player::third_person_camera`): decide si toca mirar (`Aiming` + Sniper + tercera
//!   persona a pie + sin menú/pausa + arma en la mano), aplica la rueda al zoom variable,
//!   dispara la patada del retroceso con `ShotFired` y avanza los muelles. Saca
//!   [`ScopeView`] para que la cámara y la mira CS lean el FOV y el estado `scoped`.
//! - [`sync_scope`] (PostUpdate): inserta/actualiza o quita el componente `RifleScope`.
//!
//! Reset duro al cambiar de arma o salir de la vista local; sin mira y con el fundido a
//! cero no se toca nada.

use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use city_feel::{
    ScopeFrame, ScopeState, should_be_scoped, step_scope, step_zoom, trigger_shot_kick,
    use_lite_mode,
};
use city_render::rifle_scope::RifleScope;

use crate::hud::{Paused, is_paused};
use crate::menu::Menu;
use crate::player::{CameraMode, Driving, MainCamera};
use crate::quality::Quality;
use crate::settings::Settings;
use crate::weapon::{Aiming, GripState, ShotFired, WeaponKind};

/// Estado de la mira que comparten la cámara, la mira CS y el shader.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct ScopeView {
    /// Apuntando por la mira ahora mismo (condición lógica de `should_be_scoped`).
    pub active: bool,
    /// Valores para `rifle_scope.wesl` y para ocultar el cuerpo.
    pub frame: ScopeFrame,
    /// FOV vertical objetivo (rad) para el zoom actual; la cámara lo usa si `active`.
    pub target_fov_rad: f32,
    /// Zoom suavizado [0, 1] (0 amplio, 1 estrecho).
    pub zoom_norm: f32,
    state: ScopeState,
    last_kind: Option<WeaponKind>,
    last_local: bool,
    kick_serial: u32,
}

impl Default for ScopeView {
    fn default() -> Self {
        Self {
            active: false,
            frame: ScopeFrame::default(),
            target_fov_rad: 0.0,
            zoom_norm: 0.0,
            state: ScopeState::initial(),
            last_kind: None,
            last_local: false,
            kick_serial: 0,
        }
    }
}

pub struct ScopePlugin;

impl Plugin for ScopePlugin {
    fn build(&self, app: &mut App) {
        ensure_message::<ShotFired>(app);
        ensure_message::<MouseWheel>(app);
        app.init_resource::<ScopeView>()
            .add_systems(
                Update,
                update_scope
                    .after(crate::weapon::update_aiming)
                    .before(crate::player::third_person_camera),
            )
            .add_systems(PostUpdate, sync_scope);
    }
}

fn ensure_message<T: Message>(app: &mut App) {
    if !app.world().contains_resource::<Messages<T>>() {
        app.add_message::<T>();
    }
}

fn quality_tier(q: Option<Quality>) -> u32 {
    match q {
        Some(Quality::Low) => 0,
        Some(Quality::Medium) => 1,
        _ => 2,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn update_scope(
    time: Res<Time<Real>>,
    mut view: ResMut<ScopeView>,
    aiming: Option<Res<Aiming>>,
    grip: Option<Res<GripState>>,
    driving: Option<Res<Driving>>,
    mode: Option<Res<CameraMode>>,
    menu: Option<Res<Menu>>,
    paused: Option<Res<Paused>>,
    mut wheel: MessageReader<MouseWheel>,
    mut shots: MessageReader<ShotFired>,
    cam: Query<&MainCamera>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    let dt = time.delta_secs().min(city_feel::MAX_FRAME_DT);

    // La rueda se consume siempre para no dejar eventos viejos para la cámara.
    let mut wheel_y = 0.0_f32;
    for ev in wheel.read() {
        wheel_y += ev.y;
    }

    let mode = mode.map_or(CameraMode::ThirdPerson, |m| *m);
    let driving_now = driving.as_ref().is_some_and(|d| d.0.is_some());
    let kind = grip.as_ref().map_or(WeaponKind::Pistol, |g| g.kind);
    let local_view = mode == CameraMode::ThirdPerson && !driving_now;

    // Reset duro al cambiar de arma o salir de la vista local.
    let weapon_changed = view.last_kind != Some(kind);
    let left_local = view.last_local && !local_view;
    if weapon_changed || left_local {
        view.state.reset();
        view.active = false;
        view.frame = ScopeFrame::default();
        view.target_fov_rad = 0.0;
        view.zoom_norm = 0.0;
        view.kick_serial = 0;
    }
    view.last_kind = Some(kind);
    view.last_local = local_view;

    let Some(spec) = kind.scope_spec() else {
        for _ in shots.read() {}
        view.active = false;
        if view.frame.active {
            view.frame = ScopeFrame::default();
        }
        view.target_fov_rad = 0.0;
        return;
    };

    let aiming_now = aiming.as_ref().is_some_and(|a| a.0);
    let has_firearm = grip.as_ref().is_some_and(|g| !g.unarmed && !g.stowed);
    let modal = is_paused(&paused) || menu.as_ref().is_some_and(|m| m.is_open());
    let scoped = should_be_scoped(local_view, false, false, modal, has_firearm, spec.uses_scope, aiming_now);

    // Zoom variable con la rueda solo con la mira abierta.
    if scoped && spec.variable_zoom && wheel_y.abs() > 1e-4 {
        view.state.zoom_target = step_zoom(view.state.zoom_target, wheel_y, &spec);
    }

    // Patada al disparar el francotirador; el X del *eyebox* es pseudoaleatorio determinista.
    for shot in shots.read() {
        if !scoped || shot.from.is_some() || shot.kind != WeaponKind::Sniper {
            continue;
        }
        view.kick_serial = view.kick_serial.wrapping_add(1);
        let hash = view.kick_serial.wrapping_mul(0x9E37_79B9);
        let random_x = ((hash >> 8) as f32 / (1u32 << 24) as f32) * 2.0 - 1.0;
        trigger_shot_kick(&mut view.state, &spec, random_x);
    }

    // Sin mira y con el fundido ya a cero: nada que actualizar.
    if !scoped && !view.state.is_visible() {
        view.active = false;
        view.zoom_norm = view.state.zoom_norm;
        if view.frame.active {
            view.frame = ScopeFrame::default();
        }
        return;
    }

    let aspect = windows
        .single()
        .map_or(16.0 / 9.0, |w| (w.width() / w.height().max(1.0)).max(0.1));
    let (yaw, pitch) = cam.single().map_or((0.0, 0.0), |c| (c.yaw, c.pitch));
    let frame = step_scope(&mut view.state, scoped, &spec, yaw, pitch, aspect, dt);
    view.active = scoped;
    view.frame = frame;
    view.zoom_norm = frame.zoom_norm;
    view.target_fov_rad = frame.target_fov_deg.to_radians();
}

fn sync_scope(
    view: Res<ScopeView>,
    settings: Option<Res<Settings>>,
    mut commands: Commands,
    cam: Query<(Entity, Option<&RifleScope>), With<MainCamera>>,
) {
    let Ok((e, current)) = cam.single() else { return };
    if !view.frame.active {
        if current.is_some() {
            commands.entity(e).remove::<RifleScope>();
        }
        return;
    }
    let lite = use_lite_mode(quality_tier(settings.as_ref().map(|s| s.quality)));
    let f = view.frame;
    let next = RifleScope {
        a: Vec4::new(0.5, 0.5, f.aspect, f.inner_radius),
        b: Vec4::new(f.outer_radius, f.vignette_opacity, f.eyebox.x, f.eyebox.y),
        c: Vec4::new(f.signed_defocus, f.iris, f.cross_scale, if lite { 1.0 } else { 0.0 }),
    };
    let changed = current.is_none_or(|c| c.a != next.a || c.b != next.b || c.c != next.c);
    if changed {
        commands.entity(e).insert(next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::touch::TouchPhase;
    use std::time::Duration;

    fn app_with_scope() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, ScopePlugin));
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_millis(16)));
        app.insert_resource(Aiming(true));
        app.insert_resource(Driving::default());
        app.insert_resource(CameraMode::ThirdPerson);
        app.insert_resource(Settings::default());
        let mut grip = GripState::default();
        grip.kind = WeaponKind::Sniper;
        app.insert_resource(grip);
        app.world_mut().spawn(MainCamera { yaw: 0.0, pitch: 0.0 });
        app
    }

    fn cam_scope(app: &mut App) -> Option<RifleScope> {
        let mut q = app.world_mut().query_filtered::<Option<&RifleScope>, With<MainCamera>>();
        q.single(app.world()).ok().flatten().copied()
    }

    fn wheel(app: &mut App, y: f32) {
        app.world_mut().resource_mut::<Messages<MouseWheel>>().write(MouseWheel {
            unit: bevy::input::mouse::MouseScrollUnit::Line,
            x: 0.0,
            y,
            window: Entity::PLACEHOLDER,
            phase: TouchPhase::Moved,
        });
    }

    #[test]
    fn aiming_with_sniper_opens_the_scope_and_hangs_the_material() {
        let mut app = app_with_scope();
        for _ in 0..30 {
            app.update();
        }
        let view = *app.world().resource::<ScopeView>();
        assert!(view.active && view.frame.active, "mira abierta");
        assert!(view.frame.vignette_opacity > 0.9 && view.frame.iris > 0.9);
        assert!(view.frame.hide_body);
        assert!((view.target_fov_rad.to_degrees() - 60.0).abs() < 1.5, "{}", view.target_fov_rad.to_degrees());
        let mat = cam_scope(&mut app).expect("RifleScope colgado de la cámara");
        assert!(mat.a.z > 1.0 && mat.b.y > 0.9 && mat.c.y > 0.9);
        assert_eq!(mat.c.w, 0.0, "calidad alta: sin modo lite");
        // Con calidad baja se activa el modo lite.
        app.world_mut().resource_mut::<Settings>().quality = Quality::Low;
        app.update();
        assert_eq!(cam_scope(&mut app).unwrap().c.w, 1.0);
    }

    #[test]
    fn releasing_aim_fades_out_and_removes_the_material() {
        let mut app = app_with_scope();
        for _ in 0..30 {
            app.update();
        }
        assert!(cam_scope(&mut app).is_some());
        app.world_mut().resource_mut::<Aiming>().0 = false;
        app.update();
        {
            let view = app.world().resource::<ScopeView>();
            assert!(!view.active, "ya no apunta");
            assert!(view.frame.active, "pero el iris sigue cerrándose");
        }
        for _ in 0..200 {
            app.update();
        }
        let view = *app.world().resource::<ScopeView>();
        assert!(!view.frame.active && !view.frame.hide_body);
        assert!(cam_scope(&mut app).is_none(), "sin visor se quita el material");
    }

    #[test]
    fn changing_weapon_or_leaving_local_view_resets_hard() {
        let mut app = app_with_scope();
        for _ in 0..30 {
            app.update();
        }
        assert!(cam_scope(&mut app).is_some());
        // Cambiar a pistola: se limpia al instante.
        app.world_mut().resource_mut::<GripState>().kind = WeaponKind::Rifle;
        app.update();
        let view = *app.world().resource::<ScopeView>();
        assert!(!view.active && !view.frame.active && !view.frame.hide_body);
        assert!(cam_scope(&mut app).is_none());
        // Volver al francotirador y salir a cámara libre también limpia.
        app.world_mut().resource_mut::<GripState>().kind = WeaponKind::Sniper;
        for _ in 0..30 {
            app.update();
        }
        assert!(cam_scope(&mut app).is_some());
        *app.world_mut().resource_mut::<CameraMode>() = CameraMode::Fly;
        app.update();
        let view = *app.world().resource::<ScopeView>();
        assert!(!view.active && !view.frame.active);
        assert!(cam_scope(&mut app).is_none());
    }

    #[test]
    fn wheel_changes_zoom_and_shot_kicks_the_cross() {
        let mut app = app_with_scope();
        for _ in 0..30 {
            app.update();
        }
        let base_fov = app.world().resource::<ScopeView>().target_fov_rad.to_degrees();
        for _ in 0..9 {
            wheel(&mut app, 1.0);
            app.update();
        }
        for _ in 0..120 {
            app.update();
        }
        let view = *app.world().resource::<ScopeView>();
        assert!(view.zoom_norm > 0.95, "zoom al máximo: {}", view.zoom_norm);
        let narrow_fov = view.target_fov_rad.to_degrees();
        assert!(narrow_fov < base_fov - 20.0, "{base_fov} -> {narrow_fov}");
        // Disparo: la cruz central salta y vuelve sola.
        app.world_mut().resource_mut::<Messages<ShotFired>>().write(ShotFired {
            kind: WeaponKind::Sniper,
            from: None,
        });
        app.update();
        let kicked = app.world().resource::<ScopeView>().frame.cross_scale;
        assert!(kicked > 1.0 || app.world().resource::<ScopeView>().frame.iris > 1.0);
        for _ in 0..200 {
            app.update();
        }
        let view = *app.world().resource::<ScopeView>();
        assert!((view.frame.cross_scale - 1.0).abs() < 0.01);
        assert!((view.frame.iris - 1.0).abs() < 0.01);
    }

    #[test]
    fn paused_or_menu_prevents_scoping() {
        let mut app = app_with_scope();
        app.insert_resource(Paused { active: true });
        for _ in 0..30 {
            app.update();
        }
        let view = *app.world().resource::<ScopeView>();
        assert!(!view.active && !view.frame.active);
        assert!(cam_scope(&mut app).is_none());
    }
}
