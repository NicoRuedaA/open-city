//! Ayudas del conductor: cámara lenta (C), nitro (Mayús), salida perfecta y
//! cambio de conducción (G; `OC_CONDUCCION=clasica` arranca con la clásica).
//! La física está en `city_physics::vehicle`; aquí van el reloj del juego, las
//! barras de carga, las llamas del escape, las estelas y los bordes borrosos.

use crate::player::{Driving, MainCamera, Notice};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::time::{Fixed, Real, Virtual};
use city_physics::vehicle::{handling::{HandlingStyle, LAUNCH_REVS}, Vehicle, VehicleSpec};
use city_render::speed_blur::SpeedBlur;
use std::collections::VecDeque;

/// Velocidad del reloj en cámara lenta y lo que dura una carga (s de reloj real).
const SLOW_RATE: f32 = 0.35;
const SLOW_S: f32 = 5.0;
/// Recarga: entera en 2 s de derrape a tope o en 25 s yendo rápido.
const SLOW_DRIFT_S: f32 = 2.0;
const SLOW_CRUISE_S: f32 = 25.0;
/// Propio: 100 km/h y no 161, porque en este mapa apenas se llega.
const SLOW_CRUISE_MS: f32 = 100.0 / 3.6;

/// Cámara lenta: carga [0, 1], si está en marcha y ritmo actual del reloj.
#[derive(Resource)]
pub struct SlowMotion {
    pub charge: f32,
    pub active: bool,
    pub rate: f32,
    /// Paso normal de la física, para volver a él.
    step_s: Option<f64>,
}

impl Default for SlowMotion {
    fn default() -> Self {
        Self { charge: 1.0, active: false, rate: 1.0, step_s: None }
    }
}

pub struct BoostPlugin;

impl Plugin for BoostPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SlowMotion>()
            .init_resource::<HandlingStyle>()
            .add_systems(Startup, (spawn_gauges, spawn_trails, spawn_jets, starting_style))
            .add_systems(Update, ((switch_style, slow_motion, announce).run_if(crate::hud::not_paused), show_gauges).chain())
            // Con el coche y la cámara ya en su sitio de este fotograma.
            .add_systems(PostUpdate, (trails, jets, edge_blur).before(TransformSystems::Propagate));
    }
}

/// Captura automática (`OC_DRIVE_DEMO`): enseña la cámara lenta en el derrape.
fn demo_wants(t: f32) -> bool {
    std::env::var_os("OC_DRIVE_DEMO").is_some() && (9.0..9.7).contains(&t)
}

fn slow_motion(
    real: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    driving: Res<Driving>,
    cars: Query<&Vehicle>,
    mut slow: ResMut<SlowMotion>,
    mut clock: ResMut<Time<Virtual>>,
    mut fixed: ResMut<Time<Fixed>>,
) {
    let dt = real.delta_secs().min(0.1);
    let car = driving.0.and_then(|e| cars.get(e).ok());
    let demo = demo_wants(clock.elapsed_secs());
    // Cada vez pide pulsar C de nuevo: con la tecla aún pulsada, derrapar la
    // rellenaba y se volvía a encender sola.
    slow.active = car.is_some()
        && if slow.active {
            slow.charge > 0.0 && (keys.pressed(KeyCode::KeyC) || demo)
        } else {
            slow.charge > 0.1 && (keys.just_pressed(KeyCode::KeyC) || demo)
        };
    if slow.active {
        slow.charge = (slow.charge - dt / SLOW_S).max(0.0);
    } else if let Some(v) = car {
        let cruise = if v.speed_ms > SLOW_CRUISE_MS { 1.0 / SLOW_CRUISE_S } else { 0.0 };
        slow.charge = (slow.charge + (cruise + v.show / SLOW_DRIFT_S) * dt).min(1.0);
    }
    let goal = if slow.active { SLOW_RATE } else { 1.0 };
    if slow.rate == goal {
        return;
    }
    let next = slow.rate + (goal - slow.rate) * (1.0 - (-dt * 12.0).exp());
    slow.rate = if (next - goal).abs() < 0.01 { goal } else { next };
    clock.set_relative_speed(slow.rate);
    // Pasos de física más cortos y no más espaciados: si no, iría a tirones.
    let step = *slow.step_s.get_or_insert(fixed.timestep().as_secs_f64());
    fixed.set_timestep_seconds(step * slow.rate as f64);
}

fn starting_style(mut style: ResMut<HandlingStyle>) {
    if std::env::var("OC_CONDUCCION").is_ok_and(|v| v == "clasica") {
        *style = HandlingStyle::Classic;
    }
}

/// G, al volante: alterna la conducción con ayudas de ciudad y la clásica.
fn switch_style(keys: Res<ButtonInput<KeyCode>>, driving: Res<Driving>, mut style: ResMut<HandlingStyle>, mut notice: MessageWriter<Notice>) {
    if driving.0.is_none() || !keys.just_pressed(KeyCode::KeyG) {
        return;
    }
    let (next, what) = match *style {
        HandlingStyle::City => (HandlingStyle::Classic, "clásica: giran solo las ruedas y el gas mantiene el derrape"),
        HandlingStyle::Classic => (HandlingStyle::City, "de ciudad: ayuda en las esquinas y agarra al dar gas"),
    };
    *style = next;
    notice.write(Notice(format!("Conducción {what} (G)")));
}

/// Chorros del escape con el nitro: capas huecas metidas unas en otras. Al sumarse la luz,
/// el centro brilla más y el borde se difumina.
#[derive(Component)]
struct Jet {
    x: f32,
    glow: f32,
}

const JET_RINGS: u32 = 16;
const JET_SIDES: u32 = 14;
const JET_SHELLS: u32 = 6;

/// Radio (m) y luz del chorro a la distancia `s` (0 = boca del escape, 1 = punta) en la capa
/// `k` (0 = la de dentro, 1 = la de fuera). Nace azul y fino, se ensancha y acaba en naranja.
fn jet(s: f32, k: f32) -> (f32, [f32; 3]) {
    let radius = 0.042 * (1.0 - s).sqrt() + 0.040 * (std::f32::consts::PI * s.powf(0.55)).sin().max(0.0);
    let hot = ((s + 0.25 * k - 0.12) / 0.4).clamp(0.0, 1.0);
    let light = (1.0 - s).powf(0.8) * (1.0 - 0.94 * k).powf(1.3) * 1.25;
    let mix = |blue: f32, fire: f32| (blue + (fire - blue) * hot) * light;
    (radius * (0.25 + 0.75 * k), [mix(0.30, 1.90), mix(0.65, 0.62), mix(1.90, 0.10)])
}

/// Un chorro de 1 m hacia +Z.
pub(crate) fn jet_mesh(jet: fn(f32, f32) -> (f32, [f32; 3]), shells: u32) -> Mesh {
    let (mut pos, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for shell in 0..shells {
        for ring in 0..=JET_RINGS {
            let s = ring as f32 / JET_RINGS as f32;
            let (radius, [r, g, b]) = jet(s, shell as f32 / (shells - 1) as f32);
            for side in 0..JET_SIDES {
                let (y, x) = (side as f32 / JET_SIDES as f32 * std::f32::consts::TAU).sin_cos();
                pos.push([x * radius, y * radius, s]);
                col.push([r, g, b, 1.0]);
                if ring < JET_RINGS {
                    let base = (shell * (JET_RINGS + 1) + ring) * JET_SIDES;
                    let (a, c) = (base + side, base + (side + 1) % JET_SIDES);
                    idx.extend([a, c, a + JET_SIDES, c, c + JET_SIDES, a + JET_SIDES]);
                }
            }
        }
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

/// Luz que se suma a lo que tiene detrás.
pub(crate) fn jet_material() -> StandardMaterial {
    StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, fog_enabled: false, ..default() }
}

fn spawn_jets(mut commands: Commands, meshes: Option<ResMut<Assets<Mesh>>>, materials: Option<ResMut<Assets<StandardMaterial>>>) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
    let mesh = meshes.add(jet_mesh(jet, JET_SHELLS));
    let light = materials.add(jet_material());
    for x in [-0.5, 0.5] {
        commands.spawn((
            Name::new("chorro de nitro"),
            Jet { x, glow: 0.0 },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(light.clone()),
            bevy::light::NotShadowCaster,
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

fn jets(time: Res<Time>, driving: Res<Driving>, cars: Query<(&Transform, &Vehicle, &VehicleSpec), Without<Jet>>, mut q: Query<(&mut Jet, &mut Transform, &mut Visibility)>) {
    let car = driving.0.and_then(|e| cars.get(e).ok());
    let goal = if car.is_some_and(|(_, v, _)| v.nitro_on) { 1.0 } else { 0.0 };
    for (mut jet, mut at, mut vis) in &mut q {
        jet.glow += (goal - jet.glow) * (1.0 - (-time.delta_secs() * 14.0).exp());
        let Some((t, _, spec)) = car.filter(|_| jet.glow > 0.02) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Inherited);
        // La punta tiembla, cada lado a su aire.
        let beat = time.elapsed_secs() * 60.0 + jet.x * 9.0;
        let shake = (beat * 1.9).sin() * 0.5 + (beat * 3.7).sin() * 0.3 + (beat * 0.7).sin() * 0.2;
        let wide = jet.glow * (1.0 + 0.10 * shake);
        *at = Transform {
            translation: t.transform_point(Vec3::new(jet.x, 0.32 - spec.rest_y_m, spec.size_m.z / 2.0 + 0.02)),
            rotation: t.rotation,
            scale: Vec3::new(wide, wide, jet.glow * (1.0 + 0.25 * shake)),
        };
    }
}

// ------------------------------------------------------- estelas y desenfoque

/// Puntos de cada estela, su largo (m) y su medio ancho (m). El largo no llega
/// a la cámara, que va a unos 4 m del maletero.
const TRAIL_POINTS: usize = 14;
const TRAIL_M: f32 = 3.6;
const TRAIL_HALF_M: f32 = 0.045;

/// Estelas rojas de los pilotos con el nitro: por dónde han pasado.
#[derive(Component, Default)]
struct Trails {
    past: [VecDeque<Vec3>; 2],
    /// Brillo [0, 1]: aparecen y se apagan poco a poco.
    glow: f32,
}

fn trail_mesh() -> Mesh {
    let n = TRAIL_POINTS * 4;
    let mut idx = Vec::new();
    for side in 0..2u32 {
        for i in 0..TRAIL_POINTS as u32 - 1 {
            let a = (side * TRAIL_POINTS as u32 + i) * 2;
            idx.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; n])
        .with_inserted_indices(Indices::U32(idx))
}

fn spawn_trails(mut commands: Commands, meshes: Option<ResMut<Assets<Mesh>>>, materials: Option<ResMut<Assets<StandardMaterial>>>) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
    commands.spawn((
        Name::new("estelas"),
        Trails::default(),
        Mesh3d(meshes.add(trail_mesh())),
        MeshMaterial3d(materials.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, fog_enabled: false, ..default() })),
        bevy::camera::visibility::NoFrustumCulling,
        bevy::light::NotShadowCaster,
        Transform::default(),
        Visibility::Hidden,
    ));
}

/// Deja solo los últimos `max_m` metros recorridos, del más nuevo al más viejo.
fn trim_trail(past: &mut VecDeque<Vec3>, max_m: f32) {
    let mut run = 0.0;
    let mut keep = past.len();
    for i in 1..past.len() {
        run += past[i].distance(past[i - 1]);
        if run > max_m {
            keep = i + 1;
            break;
        }
    }
    past.truncate(keep.min(TRAIL_POINTS * 4));
}

fn trails(
    time: Res<Time>,
    driving: Res<Driving>,
    cam: Query<&Transform, With<MainCamera>>,
    cars: Query<(&Transform, &Vehicle, &VehicleSpec)>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    mut q: Query<(&mut Trails, &Mesh3d, &mut Visibility)>,
) {
    let (Some(mut meshes), Ok((mut tr, mesh, mut vis)), Ok(cam)) = (meshes, q.single_mut(), cam.single()) else { return };
    let car = driving.0.and_then(|e| cars.get(e).ok());
    let goal = if car.is_some_and(|(_, v, _)| v.nitro_on) { 1.0 } else { 0.0 };
    tr.glow += (goal - tr.glow) * (1.0 - (-time.delta_secs() * 7.0).exp());
    let Some((t, _, spec)) = car.filter(|_| tr.glow > 0.02) else {
        vis.set_if_neq(Visibility::Hidden);
        tr.past = default();
        return;
    };
    vis.set_if_neq(Visibility::Inherited);
    let (mut pos, mut col) = (Vec::with_capacity(TRAIL_POINTS * 4), Vec::with_capacity(TRAIL_POINTS * 4));
    let glow = tr.glow;
    for (past, x) in tr.past.iter_mut().zip([-0.66f32, 0.66]) {
        let lamp = t.transform_point(Vec3::new(x, -0.12, spec.size_m.z / 2.0 - 0.02));
        // Un salto grande es otro coche o una recolocación.
        if past.front().is_some_and(|p| p.distance(lamp) > 8.0) {
            past.clear();
        }
        if past.front().is_none_or(|p| p.distance(lamp) > 0.02) {
            past.push_front(lamp);
        }
        trim_trail(past, TRAIL_M);
        for i in 0..TRAIL_POINTS {
            // Repartidos por lo guardado; sin historia, todos juntos en el piloto.
            let k = i as f32 / (TRAIL_POINTS - 1) as f32;
            let at = k * (past.len() - 1) as f32;
            let (a, b) = (at.floor() as usize, at.ceil() as usize);
            let p = past[a].lerp(past[b], at.fract());
            let along = past[a.saturating_sub(1)] - past[(b + 1).min(past.len() - 1)];
            let side = along.cross(cam.translation - p).normalize_or_zero() * TRAIL_HALF_M * (1.0 - 0.6 * k);
            let fade = (1.0 - k).powi(2) * glow;
            for s in [-side, side] {
                pos.push((p + s).to_array());
                col.push([2.6 * fade, 0.10 * fade, 0.06 * fade, fade]);
            }
        }
    }
    if let Some(mut m) = meshes.get_mut(&mesh.0) {
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    }
}

/// Fuerza del desenfoque: nada en ciudad tranquila, suave a partir de 80 km/h
/// y claro con el nitro.
fn blur_for(speed_ms: f32, nitro: bool) -> f32 {
    let fast = ((speed_ms - 22.0) / 38.0).clamp(0.0, 1.0) * 0.6;
    fast + if nitro { 0.4 } else { 0.0 }
}

fn edge_blur(time: Res<Time>, mut commands: Commands, driving: Res<Driving>, cars: Query<&Vehicle>, mut cam: Query<(Entity, Option<&mut SpeedBlur>), With<MainCamera>>, mut now: Local<f32>) {
    let goal = driving.0.and_then(|e| cars.get(e).ok()).map_or(0.0, |v| blur_for(v.speed_ms.hypot(v.slip_ms), v.nitro_on));
    *now += (goal - *now) * (1.0 - (-time.delta_secs() * 5.0).exp());
    let Ok((e, blur)) = cam.single_mut() else { return };
    match blur {
        Some(_) if *now < 0.01 => {
            commands.entity(e).remove::<SpeedBlur>();
        }
        Some(mut b) => b.params.x = *now,
        None if *now >= 0.01 => {
            commands.entity(e).insert(SpeedBlur { params: Vec4::new(*now, 0.0, 0.0, 0.0) });
        }
        None => {}
    }
}

fn announce(driving: Res<Driving>, cars: Query<&Vehicle>, mut on: Local<bool>, mut notice: MessageWriter<Notice>) {
    let launch = driving.0.and_then(|e| cars.get(e).ok()).map_or(0.0, |v| v.launch);
    if launch > 0.0 && !*on {
        notice.write(Notice(if launch > 0.8 { "¡Salida perfecta!" } else { "Buena salida" }.into()));
    }
    *on = launch > 0.0;
}

// ------------------------------------------------------------------ barras

#[derive(Component)]
struct Gauges;

/// Barra única bajo el coche, lo único que se ve en cámara lenta.
#[derive(Component)]
struct SlowBar;

/// Relleno y nombre de cada barra.
#[derive(Component, Clone, Copy, PartialEq)]
enum Gauge {
    Revs,
    Nitro,
    Slow,
}

/// Fila de una barra: la del nitro se quita en lo que no lo lleva.
#[derive(Component)]
struct GaugeRow(Gauge);

fn spawn_gauges(mut commands: Commands) {
    if std::env::var_os("OC_HIDE_HUD").is_some() {
        return;
    }
    spawn_slow_bar(&mut commands);
    let root = Node {
        position_type: PositionType::Absolute,
        right: Val::Px(34.0),
        bottom: Val::Px(178.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(5.0),
        padding: UiRect::all(Val::Px(9.0)),
        border_radius: BorderRadius::all(Val::Px(7.0)),
        ..default()
    };
    commands.spawn((Gauges, root, BackgroundColor(Color::srgba(0.04, 0.06, 0.09, 0.72)), ZIndex(20), Visibility::Hidden)).with_children(|p| {
        for (gauge, name) in [(Gauge::Revs, "Motor"), (Gauge::Nitro, "Nitro (Mayús)"), (Gauge::Slow, "Cámara lenta (C)")] {
            p.spawn((GaugeRow(gauge), Node { align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, column_gap: Val::Px(9.0), ..default() }))
                .with_children(|row| {
                    row.spawn((
                        Text::new(name),
                        TextFont { font_size: bevy::text::FontSize::Px(14.0), ..default() },
                        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.85)),
                    ));
                    let track = Node { width: Val::Px(170.0), height: Val::Px(9.0), border_radius: BorderRadius::all(Val::Px(4.0)), ..default() };
                    row.spawn((track, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.16)))).with_children(|bar| {
                        let fill = Node { width: Val::Percent(0.0), height: Val::Percent(100.0), border_radius: BorderRadius::all(Val::Px(4.0)), ..default() };
                        bar.spawn((gauge, fill, BackgroundColor(Color::WHITE)));
                    });
                });
        }
    });
}

fn spawn_slow_bar(commands: &mut Commands) {
    let root = Node {
        position_type: PositionType::Absolute,
        left: Val::Percent(50.0),
        bottom: Val::Percent(14.0),
        width: Val::Px(260.0),
        height: Val::Px(7.0),
        margin: UiRect::left(Val::Px(-130.0)),
        border_radius: BorderRadius::all(Val::Px(4.0)),
        ..default()
    };
    commands.spawn((SlowBar, root, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)), ZIndex(20), Visibility::Hidden)).with_children(|bar| {
        let fill = Node { width: Val::Percent(100.0), height: Val::Percent(100.0), border_radius: BorderRadius::all(Val::Px(4.0)), ..default() };
        bar.spawn((Gauge::Slow, fill, BackgroundColor(Color::WHITE)));
    });
}

fn show_gauges(
    driving: Res<Driving>,
    slow: Res<SlowMotion>,
    cars: Query<(&Vehicle, &VehicleSpec)>,
    mut root: Query<&mut Visibility, With<Gauges>>,
    mut single: Query<&mut Visibility, (With<SlowBar>, Without<Gauges>)>,
    mut rows: Query<(&GaugeRow, &mut Node), Without<Gauge>>,
    mut fills: Query<(&Gauge, &mut Node, &mut BackgroundColor)>,
) {
    let Ok(mut vis) = root.single_mut() else { return };
    let car = driving.0.and_then(|e| cars.get(e).ok());
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    vis.set_if_neq(show(car.is_some() && !slow.active));
    if let Ok(mut bar) = single.single_mut() {
        bar.set_if_neq(show(car.is_some() && slow.active));
    }
    let Some((v, spec)) = car else { return };
    for (row, mut node) in &mut rows {
        let display = if row.0 == Gauge::Nitro && spec.nitro.1 <= 0.0 { Display::None } else { Display::Flex };
        if node.display != display {
            node.display = display;
        }
    }
    for (gauge, mut node, mut color) in &mut fills {
        let (value, tint) = match gauge {
            // Verde: el momento de soltar el freno de mano en la salida.
            Gauge::Revs if v.revving && LAUNCH_REVS.contains(&v.rpm) => (v.rpm, Color::srgb(0.25, 0.9, 0.35)),
            Gauge::Revs if v.rpm > LAUNCH_REVS.end => (v.rpm, Color::srgb(0.95, 0.3, 0.2)),
            Gauge::Revs => (v.rpm, Color::srgb(0.93, 0.93, 0.9)),
            Gauge::Nitro => (v.nitro, Color::srgb(0.3, 0.6, 1.0)),
            Gauge::Slow => (slow.charge, Color::srgb(0.95, 0.75, 0.25)),
        };
        // En saltos de medio punto: rehacer la interfaz cada fotograma cuesta.
        let width = Val::Percent((value * 200.0).round() / 2.0);
        if node.width != width {
            node.width = width;
        }
        color.set_if_neq(BackgroundColor(tint));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nitro_jet_starts_blue_and_ends_in_an_orange_tip() {
        let (near, belly, tip) = (jet(0.0, 0.0), jet(0.35, 0.0), jet(0.9, 0.0));
        assert!(near.1[2] > near.1[0] && tip.1[0] > tip.1[2]);
        assert!(belly.0 > near.0 && belly.0 > tip.0 && jet(1.0, 1.0).0 < 0.01);
        // La capa de fuera es más ancha y alumbra menos.
        assert!(jet(0.3, 1.0).0 > belly.0 && jet(0.3, 1.0).1.iter().sum::<f32>() < jet(0.3, 0.0).1.iter().sum());
    }

    use std::time::Duration;

    #[test]
    fn trails_never_reach_the_camera_and_blur_waits_for_speed() {
        let mut past: VecDeque<Vec3> = (0..40).map(|i| Vec3::Z * i as f32 * 0.5).collect();
        trim_trail(&mut past, TRAIL_M);
        let len = past.back().unwrap().distance(past[0]);
        assert!((TRAIL_M..TRAIL_M + 0.51).contains(&len), "{len}");
        assert_eq!(blur_for(15.0, false), 0.0, "a 54 km/h se ve nítido");
        assert!(blur_for(20.0, true) > 0.3 && blur_for(60.0, true) <= 1.0);
    }

    /// G alterna la conducción, pero solo al volante.
    #[test]
    fn g_switches_the_handling_only_while_driving() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>().init_resource::<HandlingStyle>().add_message::<Notice>().add_systems(Update, switch_style);
        let mut press = |car: Option<Entity>| {
            app.insert_resource(Driving(car));
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release_all();
            keys.clear();
            keys.press(KeyCode::KeyG);
            app.update();
            *app.world().resource::<HandlingStyle>()
        };
        assert_eq!(press(None), HandlingStyle::City, "a pie no hace nada");
        assert_eq!(press(Some(Entity::PLACEHOLDER)), HandlingStyle::Classic);
        assert_eq!(press(Some(Entity::PLACEHOLDER)), HandlingStyle::City);
    }

    /// La cámara lenta frena el reloj, se agota y devuelve el paso de la física.
    #[test]
    fn slow_motion_drains_and_restores_the_clock() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_millis(16)))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<SlowMotion>()
            // Como el juego: «recién pulsada» dura un fotograma.
            .add_systems(Last, |mut keys: ResMut<ButtonInput<KeyCode>>| keys.clear())
            .add_systems(Update, slow_motion);
        let car = app.world_mut().spawn(Vehicle::default()).id();
        app.insert_resource(Driving(Some(car)));
        app.update();
        let step = app.world().resource::<Time<Fixed>>().timestep();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyC);
        (0..60).for_each(|_| app.update());
        assert!((app.world().resource::<Time<Virtual>>().relative_speed() - SLOW_RATE).abs() < 0.01);
        assert!(app.world().resource::<Time<Fixed>>().timestep() < step / 2);
        app.world_mut().get_mut::<Vehicle>(car).unwrap().show = 0.0;
        (0..400).for_each(|_| app.update());
        assert!(!app.world().resource::<SlowMotion>().active, "se agota");
        assert_eq!(app.world().resource::<Time<Virtual>>().relative_speed(), 1.0);
        let back = app.world().resource::<Time<Fixed>>().timestep();
        assert!(back.abs_diff(step) < Duration::from_micros(1), "{back:?}");
        app.world_mut().get_mut::<Vehicle>(car).unwrap().show = 1.0;
        for _ in 0..130 {
            app.update();
            assert!(!app.world().resource::<SlowMotion>().active, "derrapar con la C aún pulsada no la vuelve a encender");
        }
        app.world_mut().resource_mut::<SlowMotion>().charge = 0.0;
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release_all();
        (0..130).for_each(|_| app.update());
        assert!(app.world().resource::<SlowMotion>().charge > 0.95, "2 s de derrape la llenan");
    }
}
