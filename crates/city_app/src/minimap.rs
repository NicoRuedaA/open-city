//! Minimapa redondo (abajo a la izquierda): la ciudad vista desde arriba,
//! girada con la cámara y centrada en el jugador o en su coche.
//!
//! El dibujo lo pinta el juego con los ficheros de la ciudad ([`crate::map_art`]),
//! salvo que ella traiga el suyo (`map` en `city.toml`; el de Palma sale de
//! `tools/ui/mapa.py`). Encima van las patrullas (rojo y
//! azul), los agentes a pie (naranja), la última posición denunciada (rombo
//! amarillo), el norte y los sitios con chapa (`place`). Lo que queda lejos se
//! pega al borde, para saber hacia dónde está.

use crate::player::{Driving, MainCamera, PlayerVisualRoot};
use crate::police::{Police, PoliceCar};
use crate::witness::Alert;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::Vehicle;

/// Diámetro del mapa con su aro (px).
pub const MAP_PX: f32 = 244.0;
/// Hasta dónde llega el dibujo, dentro del aro (igual que en el sombreador).
const RING: f32 = 0.92;
/// Metros del centro al borde, a pie y en coche.
const RANGE_M: (f32, f32) = (90.0, 140.0);
const MAX_DOTS: usize = 16;

#[derive(AsBindGroup, Asset, TypePath, Debug, Clone)]
pub struct MapMaterial {
    /// x, z del centro (m), rumbo de arriba (rad) y metros del centro al borde.
    #[uniform(0)]
    view: Vec4,
    #[texture(1)]
    #[sampler(2)]
    city: Handle<Image>,
    /// Lo que cubre el dibujo: x0, z0, x1, z1.
    #[uniform(3)]
    area: Vec4,
}

impl MapMaterial {
    /// Cambia el dibujo por otro, y lo que cubre.
    pub fn show(&mut self, city: Handle<Image>, area: [f32; 4]) {
        (self.city, self.area) = (city, area.into());
    }
}

impl UiMaterial for MapMaterial {
    fn fragment_shader() -> ShaderRef {
        "ui/minimapa.wesl".into()
    }
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Mark {
    North,
    Place(Vec2),
    /// Última posición denunciada.
    Reported,
    /// Policía: patrullas primero, agentes después.
    Police(usize),
    /// Tiendas y encargos (`crate::marker::Blip`).
    Blip(usize),
    Player,
}

/// La letra de una marca de [`Mark::Blip`].
#[derive(Component)]
struct Letter(usize);

/// Tiendas y encargos que caben a la vez.
const MAX_BLIPS: usize = 7;

pub struct MinimapPlugin;

impl Plugin for MinimapPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(UiMaterialPlugin::<MapMaterial>::default()).add_systems(Update, update);
    }
}

/// Nodo de `size` px con el centro en el centro del mapa; se mueve con `UiTransform`.
fn centred(size: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px((MAP_PX - size) / 2.0),
        top: Val::Px((MAP_PX - size) / 2.0),
        width: Val::Px(size),
        height: Val::Px(size),
        ..default()
    }
}

pub fn spawn_minimap(parent: &mut ChildSpawnerCommands, assets: &AssetServer, materials: &mut Assets<MapMaterial>) {
    let (city, area) = match &crate::city::current().file.map {
        Some(m) => (assets.load(format!("{}://{}", city_render::plaza::CITY_SOURCE, m.image)), m.area),
        None => {
            let (image, area) = crate::map_art::paint(crate::city::current());
            (assets.add(image), area)
        }
    };
    let material = materials.add(MapMaterial { view: Vec4::new(0.0, 0.0, 0.0, RANGE_M.0), city, area: area.into() });
    parent.spawn(Node { width: Val::Px(MAP_PX), height: Val::Px(MAP_PX), flex_shrink: 0.0, ..default() }).with_children(|map| {
        map.spawn((MaterialNode(material), Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }));
        map.spawn((
            Mark::Reported,
            centred(15.0),
            BackgroundColor(Color::srgb(1.0, 0.82, 0.2)),
            Outline::new(Val::Px(2.5), Val::ZERO, Color::BLACK),
            UiTransform::from_rotation(Rot2::radians(std::f32::consts::FRAC_PI_4)),
            Visibility::Hidden,
        ));
        for i in 0..MAX_DOTS {
            let node = Node { border: UiRect::all(Val::Px(2.5)), border_radius: BorderRadius::MAX, ..centred(15.0) };
            map.spawn((Mark::Police(i), node, BackgroundColor(Color::WHITE), BorderColor::all(Color::BLACK), UiTransform::default(), Visibility::Hidden));
        }
        let city = crate::city::current();
        for place in city.file.places.iter().chain(city.extent.iter().flat_map(|e| &e.places)) {
            map.spawn((Mark::Place(place.at.into()), centred(34.0), ImageNode::new(assets.load(format!("ui/{}.png", place.icon))), UiTransform::default()));
        }
        for i in 0..MAX_BLIPS {
            let node = Node { border: UiRect::all(Val::Px(2.5)), border_radius: BorderRadius::MAX, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..centred(27.0) };
            map.spawn((Mark::Blip(i), node, BackgroundColor(Color::WHITE), BorderColor::all(Color::BLACK), UiTransform::default(), Visibility::Hidden))
                .with_child((Letter(i), Text::new(""), TextFont { font_size: bevy::text::FontSize::Px(17.0), ..default() }, TextColor(Color::BLACK)));
        }
        map.spawn((Mark::North, centred(42.0), ImageNode::new(assets.load("ui/norte.png")), UiTransform::default()));
        map.spawn((Mark::Player, centred(30.0), ImageNode::new(assets.load("ui/flecha.png")), UiTransform::default()));
    });
}

/// Rumbo (rad): 0 al norte (-z), creciendo hacia el este.
fn heading(forward: Vec3) -> f32 {
    forward.x.atan2(-forward.z)
}

/// Desplazamiento en el mapa (px desde su centro, y hacia abajo) de algo a
/// `offset` metros (x, z), con `up` de rumbo arriba y `range` metros al borde.
fn on_map(offset: Vec2, up: f32, range: f32) -> Vec2 {
    let right = Vec2::from_angle(up);
    Vec2::new(offset.dot(right), offset.dot(right.perp())) * (MAP_PX / 2.0 / range)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update(
    time: Res<Time>,
    (driving, alert): (Res<Driving>, Res<Alert>),
    mut materials: ResMut<Assets<MapMaterial>>,
    disc: Query<&MaterialNode<MapMaterial>>,
    player: Query<&Transform, With<PlayerCharacter>>,
    visual: Query<&GlobalTransform, With<PlayerVisualRoot>>,
    cam: Query<&Transform, With<MainCamera>>,
    cars: Query<&Transform, With<Vehicle>>,
    patrols: Query<&Transform, With<PoliceCar>>,
    agents: Query<&Transform, With<Police>>,
    mut marks: Query<(&Mark, &mut UiTransform, &mut Visibility, &mut BackgroundColor), Without<crate::marker::Blip>>,
    places: Query<(&crate::marker::Blip, &Transform, &Visibility)>,
    mut letters: Query<(&Letter, &mut Text)>,
    (mut dots, mut range): (Local<Vec<(Vec2, bool)>>, Local<Option<f32>>),
) {
    let (Ok(handle), Ok(player)) = (disc.single(), player.single()) else { return };
    let car = driving.0.and_then(|e| cars.get(e).ok());
    let center = car.unwrap_or(player).translation.xz();
    let facing = heading(car.map_or_else(|| visual.single().map_or(Vec3::NEG_Z, |t| t.forward().into()), |t| t.forward().into()));
    let up = cam.single().map_or(0.0, |t| heading(t.forward().into()));
    let goal = if car.is_some() { RANGE_M.1 } else { RANGE_M.0 };
    let range = range.get_or_insert(goal);
    *range += (goal - *range) * (1.0 - (-3.0 * time.delta_secs()).exp());
    let view = Vec4::new(center.x, center.y, up, *range);
    if materials.get(&handle.0).is_some_and(|m| m.view.distance(view) > 1e-3)
        && let Some(mut m) = materials.get_mut(&handle.0)
    {
        m.view = view;
    }
    dots.clear();
    dots.extend(patrols.iter().map(|t| (t.translation.xz(), true)));
    dots.extend(agents.iter().map(|t| (t.translation.xz(), false)));
    let blue = (time.elapsed_secs() * 2.5) as u32 % 2 == 0;
    // Dentro del aro con su tamaño, o encima del aro.
    let place = |at: Vec2, size: f32, edge: f32| on_map(at - center, up, *range).clamp_length_max(edge * MAP_PX / 2.0 - size / 2.0);
    let rim = MAP_PX / 2.0 - 8.0;
    // Primero a donde hay que ir; las tiendas y los encargos, solo si caben en el mapa.
    let mut blips: Vec<(crate::marker::Blip, Vec2)> = places.iter().filter(|(b, t, v)| **v != Visibility::Hidden && (b.guide || t.translation.xz().distance(center) < *range * RING)).map(|(b, t, _)| (*b, t.translation.xz())).collect();
    blips.sort_by(|a, b| b.0.guide.cmp(&a.0.guide).then(a.0.letter.cmp(&b.0.letter)));
    for (l, mut text) in &mut letters {
        let want = blips.get(l.0).map_or(' ', |b| b.0.letter);
        if !text.0.starts_with(want) {
            text.0 = want.into();
        }
    }
    let north = on_map(Vec2::NEG_Y, up, 1.0).normalize() * rim;
    for (mark, mut tf, mut vis, mut color) in &mut marks {
        let (at, turn, tint) = match *mark {
            Mark::North => (Some(north), 0.0, None),
            Mark::Place(p) => {
                // Bajo la N no se leería ninguna de las dos.
                let at = on_map(p - center, up, *range).clamp_length_max(rim);
                (Some(at).filter(|at| at.distance(north) > 38.0), 0.0, None)
            }
            Mark::Player => (Some(Vec2::ZERO), facing - up, None),
            Mark::Reported => {
                let p = alert.0.last_position.filter(|_| alert.0.level > 0).map(|p| Vec2::new(p[0], p[2]));
                (p.filter(|p| p.distance(center) > 10.0).map(|p| place(p, 18.0, RING)), std::f32::consts::FRAC_PI_4, None)
            }
            Mark::Police(i) => match dots.get(i) {
                Some(&(p, patrol)) => {
                    let tint = match (patrol, blue) {
                        (true, true) => Color::srgb(0.15, 0.35, 1.0),
                        (true, false) => Color::srgb(0.95, 0.15, 0.15),
                        _ => Color::srgb(1.0, 0.45, 0.1),
                    };
                    (Some(place(p, 15.0, RING)), 0.0, Some(tint))
                }
                None => (None, 0.0, None),
            },
            Mark::Blip(i) => match blips.get(i) {
                Some((b, p)) => (Some(place(*p, 27.0, RING)), 0.0, Some(b.tint)),
                None => (None, 0.0, None),
            },
        };
        vis.set_if_neq(if at.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some(at) = at else { continue };
        // Al medio píxel: sin tocar nada si no se ha movido.
        let at = (at * 2.0).round() / 2.0;
        let want = Val2::px(at.x, at.y);
        if tf.translation != want {
            tf.translation = want;
        }
        let turn = Rot2::radians(turn);
        if tf.rotation != turn {
            tf.rotation = turn;
        }
        if let Some(tint) = tint {
            color.set_if_neq(BackgroundColor(tint));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn the_way_you_look_is_always_up() {
        let range = 90.0;
        let edge = MAP_PX / 2.0;
        // Mirando al norte: el norte (-z) arriba y el este (+x) a la derecha.
        assert!(on_map(Vec2::new(0.0, -90.0), 0.0, range).distance(Vec2::new(0.0, -edge)) < 1e-3);
        assert!(on_map(Vec2::new(90.0, 0.0), 0.0, range).distance(Vec2::new(edge, 0.0)) < 1e-3);
        // Mirando al este: el este arriba y el norte a la izquierda.
        let east = heading(Vec3::X);
        assert!((east - FRAC_PI_2).abs() < 1e-6);
        assert!(on_map(Vec2::new(90.0, 0.0), east, range).distance(Vec2::new(0.0, -edge)) < 1e-3);
        assert!(on_map(Vec2::new(0.0, -90.0), east, range).distance(Vec2::new(-edge, 0.0)) < 1e-3);
    }
}
