//! El aspecto de la imagen: sol, cielo, bruma, revelado y efectos de cámara.
//!
//! De día, la tarde de la plaza (Nico, 2026-12-24; la noche y la lluvia salen
//! de aquí en `crate::weather`): sol bajo del suroeste, cálido,
//! con el cielo de Poly Haven `table_mountain_1_puresky` girado para que su
//! sol caiga donde el del juego (`tools/materials/import_polyhaven.py cielo`;
//! si se mueve `TO_SUN` hay que volver a generarlo).
//!
//! Los reflejos (`ScreenSpaceReflections`) solo ven lo que se pinta en el paso
//! diferido, así que todos los materiales opacos van por ahí, también los
//! propios (`water`, `glass`, `lawn`, `rubble`).
//!
//! Los efectos de la cámara los pone y los quita `crate::quality` según los ajustes.
//! Para comparar: `OC_REFLEJOS=0`, `OC_CONTACTO=0`, `OC_DESENFOQUE=0`,
//! `OC_SSAO=0`, `OC_TAA=0`, `OC_SIN_PREPASO=1`.

use crate::player::{Driving, MainCamera};
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::pbr::{ContactShadows, DefaultOpaqueRendererMethod, DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion, ScreenSpaceReflections};
use bevy::post_process::{bloom::Bloom, motion_blur::MotionBlur};
use bevy::prelude::*;
use city_render::reveal::Reveal;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};

/// Hacia el sol. Lo mismo que `SUN` en `import_polyhaven.py`.
pub const TO_SUN: Vec3 = Vec3::new(-250.0, 145.0, 215.0);

/// Brillo medio del cielo (cd/m²), acorde con el sol: la sombra se lee, pero
/// queda claramente más oscura que lo que está al sol.
pub(crate) const SKY_LUMINANCE: f32 = 600.0;

/// Contraste del revelado (1 = el del motor) y el gris que no se mueve.
const CONTRAST: f32 = 1.10;
const MID_GREY: f32 = 0.18;

/// Parte del tiempo de cada fotograma que el «obturador» está abierto: a pie
/// se nota poco al girar; conduciendo, como en el cine.
const SHUTTER_ON_FOOT: f32 = 0.18;
const SHUTTER_DRIVING: f32 = 0.5;

/// `VAR=0` apaga un efecto, diga lo que diga la calidad.
pub(crate) fn on(var: &str) -> bool {
    std::env::var(var).map_or(true, |v| v != "0")
}

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        if on("OC_REFLEJOS") {
            app.insert_resource(DefaultOpaqueRendererMethod::deferred());
        }
        app.add_systems(Update, shutter);
    }
}

pub fn spawn_sun(commands: &mut Commands) {
    // La luz del cielo la da un mapa del propio cielo (en la cámara): ilumina
    // distinto por arriba que por los lados y se refleja.
    commands.insert_resource(bevy::light::GlobalAmbientLight { brightness: 0.0, ..default() });
    commands.insert_resource(ClearColor(Color::srgb(0.70, 0.74, 0.82)));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.84, 0.62),
            illuminance: 15_000.0,
            shadow_maps_enabled: true,
            contact_shadows_enabled: true,
            ..default()
        },
        Transform::from_translation(TO_SUN).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

pub fn dress_camera(commands: &mut Commands, camera: Entity, assets: &AssetServer) {
    // Contraste con una curva que deja quieto el gris medio. El ajuste
    // `contrast` del motor no sirve: resta, los colores vivos en sombra quedan
    // en negativo y salen a manchas. Las tres zonas llevan lo mismo porque el
    // paso de sombras a medios del motor también da un salto.
    let curve = ColorGradingSection { gamma: 1.0 / CONTRAST, gain: MID_GREY.powf(1.0 / CONTRAST - 1.0), ..default() };
    commands.entity(camera).insert((
        bevy::camera::Hdr,
        bevy::camera::Exposure { ev100: 9.5 },
        // El revelado de la imagen apaga los colores y aplana: se compensa.
        ColorGrading {
            global: ColorGradingGlobal { post_saturation: 1.06, ..default() },
            shadows: curve,
            midtones: curve,
            highlights: curve,
        },
        bevy::light::Skybox {
            image: Some(assets.load("materials/polyhaven/cielo_fondo.ktx2")),
            // El blanco del fondo vale 4 veces el brillo medio del cielo; un
            // poco más para que siga igual de claro con la exposición.
            brightness: SKY_LUMINANCE * 5.0,
            ..default()
        },
        bevy::light::EnvironmentMapLight {
            diffuse_map: assets.load("materials/polyhaven/cielo_difusa.ktx2"),
            specular_map: assets.load("materials/polyhaven/cielo_reflejos.ktx2"),
            intensity: SKY_LUMINANCE,
            ..default()
        },
        // Bruma de tarde: separa la plaza de los bloques del fondo y se
        // enciende mirando hacia el sol.
        DistanceFog {
            color: Color::srgba(0.66, 0.70, 0.78, 0.88),
            directional_light_color: Color::srgba(1.0, 0.78, 0.50, 0.5),
            directional_light_exponent: 12.0,
            falloff: FogFalloff::Exponential { density: 0.0012 },
        },
        // Resplandor de lo que brilla de verdad: fuego, chispas, faros y sirenas.
        Bloom { intensity: 0.045, low_frequency_boost: 0.35, ..Bloom::NATURAL },
    ));
    if let Some(sky) = &crate::city::current().file.sky {
        open_sky(commands, camera, sky.tune);
    }
    // Profundidad de la escena antes de pintar: la usan el humo para fundirse
    // con paredes y suelo (`puff.wesl`), las sombras finas y los reflejos.
    if std::env::var_os("OC_SIN_PREPASO").is_none() {
        commands.entity(camera).insert(DepthPrepass);
    }
    // Los reflejos y las sombras finas no se llevan con el suavizado MSAA.
    commands.entity(camera).insert(bevy::render::view::Msaa::Off);
    if on("OC_REFLEJOS") {
        commands.entity(camera).insert(bevy::core_pipeline::prepass::DeferredPrepass);
    }
}

/// Cámara de una ciudad con `[sky]`: sin foto de cielo ni luz sacada de ella, que se calculan en
/// `crate::weather`, y con el revelado que les va.
fn open_sky(commands: &mut Commands, camera: Entity, tune: city_proto::sky::Tune) {
    let base = Reveal::default().look;
    commands
        .entity(camera)
        .remove::<bevy::light::Skybox>()
        .insert((
            bevy::light::EnvironmentMapLight::default(),
            ColorGrading::default(),
            Tonemapping::None,
            DebandDither::Disabled,
            Reveal { look: base * Vec4::new(tune.contrast, tune.saturation, 1.0, 1.0) },
        ));
}

/// Sombra fina donde dos cosas se tocan: letras, piedras, setos, zapatos.
pub(crate) fn contact_shadows() -> ContactShadows {
    ContactShadows { linear_steps: 16, thickness: 0.08, length: 0.25 }
}

pub(crate) fn reflections() -> ScreenSpaceReflections {
    ScreenSpaceReflections {
        // También lo muy pulido: el agua y las lunas de las tiendas.
        min_perceptual_roughness: 0.0..0.0,
        max_perceptual_roughness: 0.5..0.65,
        linear_steps: 14,
        linear_march_exponent: 1.5,
        bisection_steps: 5,
        use_secant: true,
        thickness: 0.4,
        edge_fadeout: 0.0..0.08,
    }
}

pub(crate) fn motion_blur() -> MotionBlur {
    MotionBlur { shutter_angle: SHUTTER_ON_FOOT, samples: 6 }
}

/// Sombra ambiental (SSAO): asienta los escombros en el suelo.
pub(crate) fn ambient_occlusion() -> ScreenSpaceAmbientOcclusion {
    ScreenSpaceAmbientOcclusion { radius: 1.3, constant_object_thickness: 0.5, ..default() }
}

fn shutter(driving: Res<Driving>, mut cam: Query<&mut MotionBlur, With<MainCamera>>) {
    let Ok(mut blur) = cam.single_mut() else { return };
    let goal = if driving.0.is_some() { SHUTTER_DRIVING } else { SHUTTER_ON_FOOT };
    if blur.shutter_angle != goal {
        blur.shutter_angle = goal;
    }
}
