//! Animated models of many people, without a window.

use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use bevy_face::face_core::FaceGenerator;
use bevy_face::face_render::{Renderer, headless};
use body_core::{BodyGenerator, Garment};
use closet::Closet;
use figure_export::Exporter;

use crate::batch::People;
use crate::files::file_name;

pub struct Options {
    pub output: PathBuf,
    pub people: People,
    pub model: figure_export::Options,
    /// Names of garments that everybody has on, whom they are made for.
    pub wear: Vec<String>,
}

/// Models made at once. Each takes some gigabyte while its pictures are drawn.
const WORKERS: usize = 2;

pub fn run(options: &Options) -> Result<(), Box<dyn Error>> {
    let profiles = options.people.profiles()?;
    let closet = match options.wear.is_empty() {
        true => Closet::default(),
        false => Closet::open()?,
    };
    let named = (options.wear.iter()).map(|name| closet.named(name));
    let garments: Vec<&Garment> = named.collect::<Result<Vec<_>, _>>()?.concat();
    std::fs::create_dir_all(&options.output)?;
    let start = Instant::now();
    let (device, queue) = headless()?;
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    let renderer = Renderer::new(&device, &queue, faces.topology());
    let exporter = Exporter::new(&faces, &bodies, &renderer);
    let next = AtomicUsize::new(0);
    let make = || -> Result<(), String> {
        while let Some(profile) = profiles.get(next.fetch_add(1, Ordering::Relaxed)) {
            let own: Vec<&Garment> = (garments.iter().copied())
                .filter(|garment| garment.suits(profile))
                .collect();
            let mut wanted = options.model.clone();
            if profile.age() < figure_export::ADULT {
                // Children neither fight nor have weapons.
                wanted.motions.retain(|motion| !motion.for_adults());
            }
            let model = exporter.model(profile, &wanted, &own)?;
            let path = (options.output.join(file_name(profile))).with_extension("glb");
            std::fs::write(&path, &model)
                .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
            println!("{} ({:.1} MB)", path.display(), model.len() as f64 / 1e6);
        }
        Ok(())
    };
    std::thread::scope(|scope| {
        let workers = [(); WORKERS].map(|()| scope.spawn(make));
        let done = workers.map(|worker| worker.join().expect("a model"));
        done.into_iter().collect::<Result<(), String>>()
    })?;
    let seconds = start.elapsed().as_secs_f64();
    println!("{} models in {seconds:.1} s", profiles.len());
    Ok(())
}
