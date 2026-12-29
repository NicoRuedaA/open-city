//! Runs the plugin in a Bevy app without a window. Needs a graphics card.

use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::window::ExitCondition;
use bevy_face::{
    Camera, Clothes, FacePlugin, Gaze, Portrait, Portraits, Pose, Presentation, Profile,
};

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .disable::<bevy::winit::WinitPlugin>(),
    );
    app.add_plugins(FacePlugin);
    app.finish();
    app.cleanup();
    app
}

fn with_portraits<T>(
    app: &mut App,
    run: impl FnOnce(&mut Portraits, &mut Assets<Image>) -> T,
) -> T {
    app.world_mut()
        .resource_scope(|world, mut portraits: Mut<Portraits>| {
            run(&mut portraits, &mut world.resource_mut::<Assets<Image>>())
        })
}

fn wait(app: &mut App, image: &Handle<Image>) -> Image {
    let start = Instant::now();
    while with_portraits(app, |portraits, _| portraits.is_pending(image)) {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "the portrait never arrived"
        );
        app.update();
        std::thread::sleep(Duration::from_millis(2));
    }
    app.world()
        .resource::<Assets<Image>>()
        .get(image)
        .unwrap()
        .clone()
}

#[test]
fn takes_changes_and_cancels_portraits() {
    let mut app = app();
    let profile = Profile::new(7, 30, Presentation::Neutral);
    let portrait = Portrait::new(profile).sized(128, 96);

    let single = with_portraits(&mut app, |p, images| p.request(images, portrait));
    let live = with_portraits(&mut app, |p, images| p.request_live(images, portrait));
    let first = wait(&mut app, &single);
    assert_eq!((first.width(), first.height()), (128, 96));
    assert!(
        first
            .data
            .as_ref()
            .unwrap()
            .chunks(4)
            .all(|pixel| pixel[3] == 255)
    );
    assert_eq!(first.data, wait(&mut app, &live).data);

    // Only live portraits change.
    let front = portrait.from_camera(Camera::FRONT).sized(64, 64);
    assert!(!with_portraits(&mut app, |p, _| p.update(&single, front)));
    assert!(with_portraits(&mut app, |p, _| p.update(&live, front)));
    let turned = wait(&mut app, &live);
    assert_eq!((turned.width(), turned.height()), (64, 64));

    // The newest of several quick changes wins.
    for seed in 0..5 {
        let other = Portrait::new(Profile::new(seed, 20, Presentation::Feminine)).sized(64, 64);
        with_portraits(&mut app, |p, _| p.update(&live, other));
        app.update();
    }
    let last = Portrait::new(Profile::new(4, 20, Presentation::Feminine)).sized(64, 64);
    let expected = with_portraits(&mut app, |p, images| p.request(images, last));
    assert_eq!(wait(&mut app, &expected).data, wait(&mut app, &live).data);

    // Dropping a handle halfway must not disturb anything.
    let dropped = with_portraits(&mut app, |p, images| p.request(images, portrait));
    app.update();
    drop(dropped);
    for _ in 0..20 {
        app.update();
    }
    let after = with_portraits(&mut app, |p, images| p.request(images, portrait));
    assert_eq!(first.data, wait(&mut app, &after).data);
}

#[test]
fn draws_whole_players() {
    let mut app = app();
    let head = Portrait::new(Profile::new(7, 30, Presentation::Neutral)).sized(96, 192);
    let whole = head.standing(Clothes::Street, Pose::Waving);
    let live = with_portraits(&mut app, |p, images| p.request_live(images, whole));
    let first = wait(&mut app, &live);
    assert_eq!((first.width(), first.height()), (96, 192));
    // Other clothes, and back to the portrait.
    let mut before = first.data;
    for next in [head.standing(Clothes::Kit, Pose::Waving), head] {
        assert!(with_portraits(&mut app, |p, _| p.update(&live, next)));
        let picture = wait(&mut app, &live).data;
        assert_ne!(picture, before);
        before = picture;
    }
}

#[test]
fn portraits_wear_the_clothes_of_the_player() {
    let mut app = app();
    let profile = Profile::someone(11);
    let portrait = Portrait::new(profile).sized(400, 400);
    let [dressed, plain] = [portrait, portrait.plain()].map(|portrait| {
        let image = with_portraits(&mut app, |p, images| p.request(images, portrait));
        wait(&mut app, &image).data.unwrap()
    });
    assert_ne!(dressed, plain);
    // Eyes and shoulders follow the camera, unless they were told otherwise.
    let front = portrait.from_camera(Camera::FRONT);
    assert_eq!((front.gaze, front.trunk), (Camera::FRONT.met(), 0));
    let aside = portrait.looking(Gaze::Left).from_camera(Camera::FRONT);
    assert_eq!(aside.gaze, Gaze::Left);
}
