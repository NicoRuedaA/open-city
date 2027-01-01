//! Lo que se oye y el humo y las llamas, los mismos que en el juego (`efectos/`).

use crate::car::{Current, TestCar};
use crate::vehicle::{Vehicle, VehicleIntent, VehicleSpec};
use crate::view::View;
use crate::{root, script};
use bevy::audio::{AddAudioSource, AudioPlayer, AudioSink, PlaybackSettings};
use bevy::prelude::*;
use car_effects::sound::{hit, synth_engine, synth_knock, synth_skid, synth_slam, Bump, CarVoice, Crashes, SynthClip, Tone};
use car_effects::{nitro::NitroPlugin, smoke, Driving};
use std::path::PathBuf;

/// Volumen general. Se recuerda de una vez para otra.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Loudness {
    pub level: f32,
    pub muted: bool,
}

impl Default for Loudness {
    fn default() -> Self {
        Self { level: 0.8, muted: false }
    }
}

impl Loudness {
    fn gain(self) -> f32 {
        if self.muted { 0.0 } else { self.level }
    }

    fn read(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let level = words.next()?.parse::<f32>().ok().filter(|v| (0.0..=1.0).contains(v))?;
        Some(Self { level, muted: words.next().is_some() })
    }

    fn write(self) -> String {
        format!("{:.2}{}", self.level, if self.muted { " silencio" } else { "" })
    }
}

/// Si lo que suena sale por los altavoces.
#[derive(Resource, Clone, Copy)]
struct Speakers(bool);

/// Lo último que ha sonado, para los guiones: motor, ruedas y cuántos golpes.
#[derive(Resource, Debug, Default)]
pub struct Heard {
    pub tones: [Tone; 2],
    pub hits: u32,
}

/// Motor (0) y ruedas (1), siempre sonando; lo que cambia es el volumen.
#[derive(Component)]
struct Looped(usize);

/// Un golpe y lo que le queda (s). Sin salida de sonido el motor no lo quita solo.
#[derive(Component)]
struct Once(f32);

#[derive(Resource)]
struct Hits {
    dry: [Handle<SynthClip>; 2],
    dull: Handle<SynthClip>,
}

pub struct EffectsPlugin;

impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        let kept = || std::fs::read_to_string(file()).ok().and_then(|t| Loudness::read(&t));
        let start = if script::active() { None } else { kept() }.unwrap_or_default();
        app.add_audio_source::<SynthClip>()
            .insert_resource(start)
            // Un guion no hace ruido si no se le pide, toque lo que toque.
            .insert_resource(Speakers(!script::active() || std::env::var("CE_SONIDO").is_ok_and(|v| v == "1")))
            .init_resource::<Heard>()
            .add_message::<Bump>()
            // Aquí no hay ciudad: el suelo es la explanada.
            .add_plugins((car_effects::puff::PuffPlugin { ground: |_| 0.0 }, NitroPlugin))
            .add_systems(Startup, setup)
            .add_systems(Update, (lead, smoke::tyre_smoke.run_if(|view: Res<View>| view.smoke), loops, bumps, quiet, remember));
    }
}

fn file() -> PathBuf {
    root().join(".cache/volumen")
}

fn setup(mut commands: Commands, mut clips: ResMut<Assets<SynthClip>>) {
    let mut clip = |samples: Vec<f32>| clips.add(SynthClip { samples: samples.into() });
    for (i, samples) in [synth_engine(), synth_skid()].into_iter().enumerate() {
        commands.spawn((Looped(i), AudioPlayer(clip(samples)), PlaybackSettings::LOOP.with_volume(bevy::audio::Volume::Linear(0.0))));
    }
    let hits = Hits { dry: [clip(synth_knock(0)), clip(synth_knock(1))], dull: clip(synth_slam()) };
    commands.insert_resource(hits);
}

/// Las llamas y las estelas son las del coche que se prueba.
fn lead(view: Res<View>, current: Res<Current>, mut driving: ResMut<Driving>) {
    driving.0 = current.entity.filter(|_| view.flames && current.ready);
}

fn loops(
    time: Res<Time<Virtual>>,
    (loudness, speakers): (Res<Loudness>, Res<Speakers>),
    current: Res<Current>,
    cars: Query<(&Vehicle, &VehicleIntent, &VehicleSpec), With<TestCar>>,
    mut sinks: Query<(&Looped, &mut AudioSink)>,
    mut voice: Local<CarVoice>,
    mut heard: ResMut<Heard>,
) {
    // En pausa el reloj no corre: se cuenta por fotogramas para que se apague igual.
    let (dt, gain) = if time.is_paused() { (1.0 / 60.0, 0.0) } else { (time.delta_secs().min(0.05), loudness.gain()) };
    let car = current.entity.filter(|_| current.ready).and_then(|e| cars.get(e).ok());
    heard.tones = voice.follow(dt, gain, time.relative_speed(), car);
    for (which, mut sink) in sinks.iter_mut().filter(|_| speakers.0) {
        heard.tones[which.0].put(&mut sink);
    }
}

fn bumps(time: Res<Time<Real>>, (loudness, speakers): (Res<Loudness>, Res<Speakers>), mut hits: MessageReader<Bump>, sounds: Option<Res<Hits>>, mut commands: Commands, mut crashes: Local<Crashes>, mut heard: ResMut<Heard>) {
    let new = crashes.hear(time.delta_secs(), hits.read().copied());
    if new.is_empty() {
        return;
    }
    heard.hits = crashes.heard;
    let (Some(sounds), gain) = (sounds, loudness.gain()) else { return };
    if gain <= 0.0 || !speakers.0 {
        return;
    }
    for bump in new {
        let (dry, dull) = hit(bump.push_ms);
        let which = &sounds.dry[heard.hits as usize % 2];
        for (clip, tone) in std::iter::once((which, dry)).chain(dull.map(|t| (&sounds.dull, t))) {
            let play = PlaybackSettings::DESPAWN.with_volume(bevy::audio::Volume::Linear(tone.volume * gain)).with_speed(tone.speed);
            commands.spawn((Once(2.0), AudioPlayer(clip.clone()), play));
        }
    }
}

fn quiet(time: Res<Time<Real>>, mut commands: Commands, mut hits: Query<(Entity, &mut Once)>) {
    for (e, mut left) in &mut hits {
        left.0 -= time.delta_secs();
        if left.0 <= 0.0 {
            commands.entity(e).despawn();
        }
    }
}

/// Apunta el volumen medio segundo después del último cambio.
fn remember(time: Res<Time<Real>>, loudness: Res<Loudness>, mut wait: Local<Option<f32>>) {
    if script::active() {
        return;
    }
    if loudness.is_changed() && !loudness.is_added() {
        *wait = Some(0.5);
    }
    let Some(left) = wait.as_mut() else { return };
    *left -= time.delta_secs();
    if *left <= 0.0 {
        *wait = None;
        let _ = std::fs::create_dir_all(root().join(".cache"));
        let _ = std::fs::write(file(), loudness.write());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_volume_is_remembered_and_nonsense_is_ignored() {
        for l in [Loudness::default(), Loudness { level: 0.35, muted: true }, Loudness { level: 0.0, muted: false }] {
            assert_eq!(Loudness::read(&l.write()), Some(l));
        }
        assert!(["", "mucho", "7", "-1", "NaN"].iter().all(|t| Loudness::read(t).is_none()));
    }
}
