//! Campo de pruebas del protagonista: lo mismo que se hace en el juego, sin ciudad y arrancando en segundos.
//! Teclas en pantalla (F1) y en gameplay/README.md.

mod panel;
mod range;
mod scene;
mod script;
mod track;

use bevy::asset::io::AssetSourceBuilder;
use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};
use gameplay as gp;

/// Todo como al principio: gente, coche, cosas rotas, vida y balas.
#[derive(Message, Debug, Clone, Copy)]
pub struct Reset;

fn main() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/escenario");
    if let Err(e) = city_proto::city::open_at(std::path::Path::new(root)) {
        eprintln!("no se puede abrir el escenario ({root}): {e}");
        std::process::exit(1);
    }
    let scripted = script::active();
    let window = Window {
        title: "Open City: campo de pruebas".into(),
        resolution: if scripted { WindowResolution::new(1920, 1080).with_scale_factor_override(1.0) } else { WindowResolution::new(1600, 900) },
        // Con un guion, nunca una ventana encima del escritorio.
        visible: !scripted,
        present_mode: if scripted { PresentMode::AutoNoVsync } else { PresentMode::AutoVsync },
        ..default()
    };
    let assets = scene::assets_dir();
    let cars = assets.join("..").join(car_files::DIR);
    let exit = App::new()
        .register_asset_source(car_files::SOURCE, AssetSourceBuilder::platform_default(&cars.to_string_lossy(), None))
        // Tras un tirón se va un instante a cámara lenta en vez de encadenar pasos de física.
        .insert_resource(Time::<Virtual>::from_max_delta(std::time::Duration::from_millis(50)))
        .add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }).set(AssetPlugin { file_path: assets.to_string_lossy().into_owned(), ..default() }))
        .add_plugins((city_physics::physics_plugins(), gp::game::spanish_font))
        .add_plugins((city_stream::CityStreamPlugin, city_physics::CityPhysicsPlugin, city_render::CityRenderPlugin, city_physics::character::CharacterPlugin, city_physics::vehicle::VehiclePlugin))
        // Lo del protagonista, igual que en el juego.
        .add_plugins((gp::player::PlayerPlugin, gp::figures::FiguresPlugin, gp::weapon::WeaponPlugin, gp::fists::FistsPlugin, gp::blast::BlastPlugin, gp::people::PeoplePlugin, gp::ragdoll::RagdollPlugin, gp::health::HealthPlugin))
        .add_plugins((gp::driving::DrivingPlugin, gp::boost::BoostPlugin, gp::seat::SeatPlugin, gp::dents::DentsPlugin, gp::charred::CharredPlugin, gp::config::DestructionPlugin))
        .add_plugins((gp::sound::SoundPlugin::default(), gp::shake::ShakePlugin, gp::feel::FeelPlugin, gp::crosshair::CrosshairPlugin, gp::scope::ScopePlugin))
        .init_resource::<gp::settings::Settings>()
        // Aquí nadie circula, y se llevan todas las armas.
        .insert_resource(gp::cars::Traffic(Vec::new()))
        .insert_resource(gp::weapon::Ammo::default())
        .add_message::<Reset>()
        .add_plugins((track::TrackPlugin, range::RangePlugin, scene::ScenePlugin, panel::PanelPlugin, script::ScriptPlugin))
        .run();
    // Se sale sin desmontar el controlador de la gráfica: si aún está preparando dibujos en segundo plano, al
    // desmontarlo se cae. Aquí no queda nada por guardar.
    let _ = std::io::Write::flush(&mut std::io::stdout());
    // SAFETY: `_exit` solo termina el proceso.
    unsafe {
        libc::_exit(match exit {
            AppExit::Success => 0,
            AppExit::Error(code) => code.get().into(),
        })
    }
}
