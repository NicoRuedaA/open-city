//! car-editor: ver, ajustar y conducir coches. Teclas en la pestaña «Ver» y en README.md.

use avian3d::prelude::*;
use bevy::asset::io::AssetSourceBuilder;
use bevy::prelude::*;
use bevy::window::{PresentMode, WindowMode, WindowResolution};
use car_editor::car::{Current, Order};
use car_editor::models::Garage;
use car_editor::{blender, camera, car, controls, convoy, dents, effects, meter, panel, root, script, track, vehicle, view, PHOTOS};
use std::path::PathBuf;

fn main() {
    let scripted = script::active();
    let window = Window {
        title: "car-editor".into(),
        resolution: if scripted { WindowResolution::new(1920, 1080).with_scale_factor_override(1.0) } else { WindowResolution::new(1600, 900) },
        mode: WindowMode::Windowed,
        // Con un guion, nunca una ventana encima del escritorio.
        visible: !scripted,
        present_mode: if scripted { PresentMode::AutoNoVsync } else { PresentMode::AutoVsync },
        ..default()
    };
    let files = |dir: &str| AssetSourceBuilder::platform_default(&root().join(dir).to_string_lossy(), None);
    let exit = App::new()
        // Antes que los del motor, que ya no admite más. Lo demás (el cielo) va en `assets/`.
        .register_asset_source(car_files::SOURCE, files("listos"))
        .register_asset_source(PHOTOS, files(PHOTOS))
        // Tras un tirón se va un instante a cámara lenta en vez de encadenar pasos de física.
        .insert_resource(Time::<Virtual>::from_max_delta(std::time::Duration::from_millis(50)))
        .insert_resource(Garage::read(&root().join("listos")))
        // Cerrar pasa por el panel, que pregunta si queda algo sin guardar.
        .add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), close_when_requested: false, ..default() }).set(AssetPlugin { file_path: car_editor::assets().to_string_lossy().into_owned(), ..default() }))
        .add_plugins((PhysicsPlugins::default(), vehicle::VehiclePlugin, track::TrackPlugin))
        .add_plugins((panel::PanelPlugin, camera::CameraPlugin, car::CarPlugin, convoy::ConvoyPlugin, dents::DentsPlugin, view::ViewPlugin, controls::ControlsPlugin, meter::MeterPlugin, blender::BlenderPlugin, effects::EffectsPlugin, script::ScriptPlugin))
        .add_systems(Startup, first)
        .add_systems(Update, remember)
        .run();
    // Se sale sin desmontar el controlador de la gráfica: si aún está preparando dibujos en segundo plano, al
    // desmontarlo se cae. Aquí ya no queda nada por guardar.
    let _ = std::io::Write::flush(&mut std::io::stdout());
    // SAFETY: `_exit` solo termina el proceso.
    unsafe {
        libc::_exit(match exit {
            AppExit::Success => 0,
            AppExit::Error(code) => code.get().into(),
        })
    }
}

fn last_file() -> PathBuf {
    root().join(".cache/ultimo-coche")
}

/// Se empieza con el último que se estuvo probando.
fn first(garage: Res<Garage>, mut orders: MessageWriter<Order>) {
    for n in &garage.notes {
        warn!("{n}");
    }
    info!("{} coches", garage.cars.len());
    let last = std::fs::read_to_string(last_file()).ok().and_then(|id| garage.find(id.trim()));
    if !garage.cars.is_empty() {
        orders.write(Order::Pick(last.or(garage.find("nissan_skyline_r34")).unwrap_or(0)));
    }
}

fn remember(garage: Res<Garage>, current: Res<Current>, mut last: Local<Option<usize>>) {
    if script::active() || !current.ready || *last == Some(current.index) {
        return;
    }
    *last = Some(current.index);
    let _ = std::fs::create_dir_all(root().join(".cache"));
    let _ = std::fs::write(last_file(), &garage.cars[current.index].id);
}
