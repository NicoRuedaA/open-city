//! Cambia el cálculo de reflejos del motor por el nuestro (`reflections.wesl`).

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;
use std::path::{Path, PathBuf};

const ENGINE_SHADER: &str = "bevy_pbr/ssr.wesl";

pub fn replace_engine_shader(app: &mut App) {
    app.world_mut().resource_mut::<EmbeddedAssetRegistry>().insert_asset(
        PathBuf::from(ENGINE_SHADER),
        Path::new(ENGINE_SHADER),
        include_bytes!("reflections.wesl").as_slice(),
    );
    // El motor ya había pedido el suyo al montarse: se pide otra vez.
    app.add_systems(Startup, |assets: Res<AssetServer>| assets.reload(format!("embedded://{ENGINE_SHADER}")));
}
