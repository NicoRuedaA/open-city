//! A few portraits in a Bevy window.

use bevy::prelude::*;
use bevy_face::{FacePlugin, Portrait, Portraits, Presentation, Profile};

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, FacePlugin))
        .add_systems(Startup, setup)
        .run();
}

fn setup(
    mut commands: Commands,
    mut portraits: ResMut<Portraits>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.spawn(Camera2d);
    let presentations = [
        Presentation::Masculine,
        Presentation::Feminine,
        Presentation::Neutral,
    ];
    for (index, presentation) in presentations.into_iter().enumerate() {
        let profile = Profile::from_text(&format!("player {index}"), 24, presentation);
        let portrait = Portrait::new(profile).sized(400, 400);
        commands.spawn((
            Sprite::from_image(portraits.request(&mut images, portrait)),
            Transform::from_xyz((index as f32 - 1.0) * 410.0, 0.0, 0.0),
        ));
    }
}
