//! Puertas de la ciudad (`[[door]]` de city.toml): con la E se pasa de la calle a una sala y
//! vuelta. La sala es un modelo puesto donde no estorbe; aquí solo se mueve a quien juega. Los
//! barcos del municipio (`[[boat]]`) son lo mismo, de un muelle a otro.

use crate::marker::{spawn_marker, Blip};
use crate::player::{CameraMode, Driving, MainCamera, Notice, PlayerVisualRoot};
use crate::shop::Counter;
use crate::witness::Alert;
use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};
use city_proto::city::{Door, DoorSide};

/// Radio en el que la puerta se ofrece (m).
const NEAR_M: f32 = 1.3;
/// Y el barco (m): se espera en el muelle, no delante de una puerta.
const PIER_M: f32 = 2.5;
const TINT: Color = Color::srgba(0.98, 0.86, 0.55, 0.8);
const BOAT_TINT: Color = Color::srgba(0.45, 0.80, 1.0, 0.8);

pub struct DoorsPlugin;

impl Plugin for DoorsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Counter>()
            .insert_resource(Doors(standing(crate::city::current())))
            .add_systems(Startup, mark)
            .add_systems(Update, cross.run_if(crate::hud::not_paused));
    }
}

#[derive(Resource, Debug, Default)]
pub struct Doors(pub Vec<Passage>);

/// Una puerta o un barco.
#[derive(Debug, Clone)]
pub struct Passage {
    pub door: Door,
    pub boat: bool,
}

impl Passage {
    fn reach(&self) -> f32 {
        if self.boat { PIER_M } else { NEAR_M }
    }
    /// Lo que se dice al llegar, según el lado en el que se está.
    fn offer(&self, inside: bool) -> String {
        match (self.boat, inside) {
            (false, false) => format!("E: entrar en {}", self.door.name),
            (false, true) => "E: salir a la calle".into(),
            (true, false) => format!("E: coger el barco a {}", self.door.name),
            (true, true) => "E: coger el barco de vuelta".into(),
        }
    }
}

/// Las puertas de la ciudad, con las alturas ya puestas sobre el suelo.
fn standing(city: &crate::city::City) -> Vec<Passage> {
    let boats = city.extent.iter().flat_map(|e| &e.boats).map(|d| Passage { door: d.clone(), boat: true });
    let mut doors: Vec<Passage> = city.file.doors.iter().map(|d| Passage { door: d.clone(), boat: false }).chain(boats).collect();
    for side in doors.iter_mut().flat_map(|d| [&mut d.door.outside, &mut d.door.inside]) {
        side.at[1] += city.ground(side.at[0], side.at[2]);
    }
    doors
}

fn mark(mut commands: Commands, doors: Res<Doors>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for d in &doors.0 {
        let (radius, blip) = if d.boat { (1.6, Blip { letter: 'B', tint: BOAT_TINT, guide: false }) } else { (0.8, Blip { letter: 'P', tint: TINT, guide: false }) };
        for side in [d.door.outside, d.door.inside] {
            spawn_marker(&mut commands, &mut meshes, &mut materials, Vec3::from(side.at) + Vec3::Y * 0.02, radius, blip);
        }
    }
}

/// La puerta que hay al lado de unos pies, y si se está dentro.
fn beside(doors: &[Passage], feet: Vec3) -> Option<(&Passage, bool)> {
    let near = |s: &DoorSide, reach: f32| {
        let gap = Vec3::from(s.at) - feet;
        gap.xz().length() < reach && gap.y.abs() < 1.5
    };
    doors.iter().find_map(|d| if near(&d.door.outside, d.reach()) { Some((d, false)) } else { near(&d.door.inside, d.reach()).then_some((d, true)) })
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn cross(
    keys: Res<ButtonInput<KeyCode>>,
    doors: Res<Doors>,
    (mode, driving, alert): (Res<CameraMode>, Res<Driving>, Option<Res<Alert>>),
    mut counter: ResMut<Counter>,
    mut player: Query<(&mut Transform, Option<&mut LinearVelocity>), With<PlayerCharacter>>,
    mut visual: Query<&mut PlayerVisualRoot>,
    mut camera: Query<&mut MainCamera>,
    mut notice: MessageWriter<Notice>,
    mut said: Local<bool>,
) {
    let Ok((mut at, vel)) = player.single_mut() else { return };
    let here = beside(&doors.0, at.translation - Vec3::Y * FLOAT_HEIGHT_M).filter(|_| driving.0.is_none() && *mode == CameraMode::ThirdPerson);
    if counter.door != here.is_some() {
        counter.door = here.is_some();
    }
    let Some((door, inside)) = here else {
        *said = false;
        return;
    };
    if !std::mem::replace(&mut *said, true) {
        notice.write(Notice(door.offer(inside)));
    }
    if !keys.just_pressed(KeyCode::KeyE) {
        return;
    }
    if (door.boat || !inside) && alert.is_some_and(|a| a.0.level > 0) {
        notice.write(Notice(if door.boat { "Con la policía detrás el barco no sale" } else { "Con la policía detrás no te abren" }.into()));
        return;
    }
    let to = if inside { door.door.outside } else { door.door.inside };
    at.translation = Vec3::from(to.at) + Vec3::Y * (FLOAT_HEIGHT_M + 0.02);
    if let Some(mut vel) = vel {
        vel.0 = Vec3::ZERO;
    }
    let look = Vec3::new(to.towards[0] - to.at[0], 0.0, to.towards[1] - to.at[2]).normalize_or(Vec3::NEG_Z);
    visual.iter_mut().for_each(|mut v| v.face(look));
    for mut c in &mut camera {
        (c.yaw, c.pitch) = ((-look.x).atan2(-look.z), 0.0);
    }
    *said = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (App, Entity) {
        world_with(false)
    }

    fn world_with(boat: bool) -> (App, Entity) {
        let side = |at, towards| DoorSide { at, towards };
        let door = Door { name: "la Catedral".into(), outside: side([10.0, 0.0, 10.0], [10.0, 0.0]), inside: side([10.0, 200.0, 30.0], [20.0, 30.0]) };
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<CameraMode>()
            .init_resource::<Driving>()
            .init_resource::<Counter>()
            .insert_resource(Doors(vec![Passage { door, boat }]))
            .add_message::<Notice>()
            .add_systems(Update, cross);
        let p = app.world_mut().spawn((PlayerCharacter, Transform::from_xyz(10.5, FLOAT_HEIGHT_M, 10.0))).id();
        (app, p)
    }

    fn press(app: &mut App) {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyE);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::KeyE);
        keys.clear();
    }

    #[test]
    fn the_door_goes_in_and_out() {
        let (mut app, p) = world();
        let feet = |app: &App| app.world().get::<Transform>(p).unwrap().translation - Vec3::Y * FLOAT_HEIGHT_M;
        app.update();
        assert!(app.world().resource::<Counter>().takes_e(), "al lado se ofrece");
        press(&mut app);
        assert!(feet(&app).distance(Vec3::new(10.0, 200.0, 30.0)) < 0.1, "{}", feet(&app));
        app.update();
        press(&mut app);
        assert!(feet(&app).distance(Vec3::new(10.0, 0.0, 10.0)) < 0.1, "{}", feet(&app));
    }

    #[test]
    fn the_boat_waits_on_the_pier_and_does_not_run_from_the_police() {
        let (mut app, p) = world_with(true);
        app.world_mut().get_mut::<Transform>(p).unwrap().translation.x = 12.0;
        app.insert_resource(Alert::default());
        app.world_mut().resource_mut::<Alert>().0.level = 1;
        press(&mut app);
        assert!(app.world().get::<Transform>(p).unwrap().translation.y < 5.0, "con policía no sale");
        app.world_mut().resource_mut::<Alert>().0.level = 0;
        press(&mut app);
        assert!(app.world().get::<Transform>(p).unwrap().translation.y > 100.0, "llega a la isla");
    }

    #[test]
    fn far_or_driving_there_is_no_door() {
        let (mut app, p) = world();
        app.world_mut().get_mut::<Transform>(p).unwrap().translation.x = 14.0;
        press(&mut app);
        assert_eq!(app.world().get::<Transform>(p).unwrap().translation.x, 14.0);
        app.world_mut().get_mut::<Transform>(p).unwrap().translation.x = 10.0;
        app.world_mut().resource_mut::<Driving>().0 = Some(p);
        press(&mut app);
        assert!(app.world().get::<Transform>(p).unwrap().translation.y < 5.0);
        assert!(!app.world().resource::<Counter>().takes_e());
    }
}
