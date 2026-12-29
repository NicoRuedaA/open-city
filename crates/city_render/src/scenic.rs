//! Lo que rodea a la parte de la ciudad por la que se anda: modelos de fondo y el mar.

use crate::facade_materials::polyhaven_texture;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::math::Affine2;
use bevy::prelude::*;

/// Modelo de la ciudad con distancia máxima o que no da sombra. Va en su raíz.
#[derive(Component, Debug, Clone, Copy)]
pub struct Scenic {
    /// Metros a partir de los que no se ve; 0, siempre.
    pub hide_beyond: f32,
    pub backdrop: bool,
}

/// Pasa lo de [`Scenic`] a cada malla del modelo según se va montando. La distancia se mide al
/// centro de cada malla, no al del modelo entero.
pub(crate) fn dress(mut commands: Commands, new: Query<Entity, Added<Mesh3d>>, parents: Query<&ChildOf>, roots: Query<&Scenic>) {
    if roots.is_empty() {
        return;
    }
    for mesh in &new {
        let Some(look) = parents.iter_ancestors(mesh).find_map(|e| roots.get(e).ok()) else { continue };
        let mut e = commands.entity(mesh);
        if look.backdrop {
            e.insert(NotShadowCaster);
        }
        if look.hide_beyond > 0.0 {
            e.insert(VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(0.0, look.hide_beyond) });
        }
    }
}

/// Desde dónde se encienden las luces de una casa del decorado (m).
const LIT_M: f32 = 38.0;

/// Luz de un piso de una casa en la que se entra ([`city_proto::rooms`]).
#[derive(Component)]
pub(crate) struct RoomLight;

pub(crate) fn room_lights(commands: &mut Commands, rooms: &[city_proto::rooms::Room]) {
    for room in rooms {
        let [x, z] = [0, 1].map(|k| room.corners.iter().map(|c| c[k]).sum::<f32>() / 4.0);
        let reach = room.corners.iter().map(|c| (c[0] - x).hypot(c[1] - z)).fold(0.0, f32::max);
        for y in &room.floors {
            commands.spawn((
                Name::new("luz de una casa"),
                RoomLight,
                PointLight { color: Color::srgb(1.0, 0.93, 0.82), intensity: 160_000.0, range: reach + 2.5, radius: 0.3, shadow_maps_enabled: false, ..default() },
                Transform::from_xyz(x, y + 2.3, z),
                Visibility::Hidden,
            ));
        }
    }
}

/// Solo cuentan las de las casas que se tienen al lado.
pub(crate) fn light_rooms(eyes: Query<&GlobalTransform, With<Camera3d>>, mut lights: Query<(&Transform, &mut Visibility), With<RoomLight>>) {
    for (at, mut vis) in &mut lights {
        let near = eyes.iter().any(|e| e.translation().distance_squared(at.translation) < LIT_M * LIT_M);
        vis.set_if_neq(if near { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Media anchura del mar (m): lo que ve la cámara (16 km) desde el borde del mapa más lejano (18 km).
const REACH_M: f32 = 36_000.0;
/// Metros que ocupa el dibujo de las olas.
const WAVES_M: f32 = 11.0;

/// Mar abierto: refleja el cielo y las olas se mueven despacio.
#[derive(Component)]
pub(crate) struct Sea;

pub(crate) fn sea(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, assets: &AssetServer, level: f32, holes: &[[city_proto::city::Point; 4]]) -> impl Bundle {
    let mesh = Plane3d::new(Vec3::Y, Vec2::splat(REACH_M)).mesh().build().with_generated_tangents().expect("plano con normales y UV");
    let mesh = if holes.is_empty() { mesh } else { crate::drape::cut(&mesh, holes) };
    let material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.055, 0.16, 0.20),
        perceptual_roughness: 0.16,
        reflectance: 0.45,
        normal_map_texture: Some(polyhaven_texture(assets, "agua_nor", false)),
        uv_transform: waves(0.0),
        ..default()
    });
    (Name::new("mar"), Sea, Mesh3d(meshes.add(mesh)), MeshMaterial3d(material), Transform::from_xyz(0.0, level, 0.0), NotShadowCaster)
}

/// Dibujo de las olas en el segundo `t`. Cada pasada completa vuelve a empezar igual.
fn waves(t: f32) -> Affine2 {
    let drift = Vec2::new(0.031, 0.019) * t;
    Affine2::from_scale_angle_translation(Vec2::splat(2.0 * REACH_M / WAVES_M), 0.0, drift.fract())
}

pub(crate) fn roll(time: Res<Time>, seas: Query<&MeshMaterial3d<StandardMaterial>, With<Sea>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for sea in &seas {
        if let Some(mut m) = materials.get_mut(&sea.0) {
            m.uv_transform = waves(time.elapsed_secs());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// De lejos, las luces de las casas no cuentan.
    #[test]
    fn rooms_are_lit_only_from_nearby() {
        let mut app = App::new();
        let room = city_proto::rooms::Room { name: "Prueba".into(), corners: [[0.0, 0.0], [8.0, 0.0], [8.0, 6.0], [0.0, 6.0]], floors: vec![1.0, 5.0], door: [[2.0, -1.0], [2.0, 1.0]], stairs: None };
        app.add_systems(Startup, move |mut commands: Commands| room_lights(&mut commands, std::slice::from_ref(&room)));
        app.add_systems(Update, light_rooms);
        let eye = app.world_mut().spawn((Camera3d::default(), GlobalTransform::from_xyz(4.0, 2.0, -10.0))).id();
        app.update();
        let lit = |app: &mut App| app.world_mut().query::<(&RoomLight, &Visibility)>().iter(app.world()).filter(|l| *l.1 != Visibility::Hidden).count();
        assert_eq!(lit(&mut app), 2);
        app.world_mut().entity_mut(eye).insert(GlobalTransform::from_xyz(4.0, 2.0, -60.0));
        app.update();
        assert_eq!(lit(&mut app), 0);
    }

    /// Solo cambian las mallas que cuelgan de un modelo de fondo.
    #[test]
    fn only_backdrop_meshes_are_hidden_from_afar() {
        let mut app = App::new();
        app.add_systems(Update, dress);
        let mesh = || Mesh3d(Handle::default());
        let root = app.world_mut().spawn(Scenic { hide_beyond: 600.0, backdrop: true }).id();
        let node = app.world_mut().spawn(ChildOf(root)).id();
        let far = app.world_mut().spawn((mesh(), ChildOf(node))).id();
        let near = app.world_mut().spawn(mesh()).id();
        app.update();
        let range = app.world().get::<VisibilityRange>(far).expect("se esconde de lejos");
        assert!(range.use_aabb && range.end_margin.end == 600.0);
        assert!(app.world().get::<NotShadowCaster>(far).is_some());
        assert!(app.world().get::<VisibilityRange>(near).is_none() && app.world().get::<NotShadowCaster>(near).is_none());
    }
}
