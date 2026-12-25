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
//! Para comparar: `OC_REFLEJOS=0`, `OC_CONTACTO=0`, `OC_DESENFOQUE=0`,
//! `OC_SSAO=0`, `OC_TAA=0`, `OC_SIN_PREPASO=1`.

use crate::player::{Driving, MainCamera};
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::pbr::{ContactShadows, DefaultOpaqueRendererMethod, DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion, ScreenSpaceReflections};
use bevy::post_process::{bloom::Bloom, motion_blur::MotionBlur};
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};

/// Hacia el sol. Lo mismo que `SUN` en `import_polyhaven.py`.
pub(crate) const TO_SUN: Vec3 = Vec3::new(-250.0, 145.0, 215.0);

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

fn on(var: &str) -> bool {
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
    // Profundidad de la escena antes de pintar: la usan el humo para fundirse
    // con paredes y suelo (`puff.wesl`), las sombras finas y los reflejos.
    if std::env::var_os("OC_SIN_PREPASO").is_none() {
        commands.entity(camera).insert(DepthPrepass);
    }
    // Sombra fina donde dos cosas se tocan: letras, piedras, setos, zapatos.
    if on("OC_CONTACTO") {
        commands.entity(camera).insert(ContactShadows { linear_steps: 16, thickness: 0.08, length: 0.25 });
    }
    if on("OC_REFLEJOS") {
        commands.entity(camera).insert((
            bevy::core_pipeline::prepass::DeferredPrepass,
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
            },
        ));
    }
    if on("OC_DESENFOQUE") {
        commands.entity(camera).insert(MotionBlur { shutter_angle: SHUTTER_ON_FOOT, samples: 6 });
    }
    // Sombra ambiental (SSAO): asienta los escombros en el suelo. Obliga a
    // cambiar el suavizado de bordes MSAA por otro, igual que los reflejos.
    commands.entity(camera).insert(bevy::render::view::Msaa::Off);
    if on("OC_SSAO") {
        commands.entity(camera).insert(ScreenSpaceAmbientOcclusion { radius: 1.3, constant_object_thickness: 0.5, ..default() });
    }
    // Suavizado que promedia varios fotogramas: quita el parpadeo de rejas y
    // ventanas lejanas y el grano de los reflejos.
    if on("OC_TAA") {
        commands.entity(camera).insert((
            bevy::anti_alias::taa::TemporalAntiAliasing::default(),
            bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening { sharpening_strength: 0.35, ..default() },
        ));
    } else {
        commands.entity(camera).insert(bevy::anti_alias::fxaa::Fxaa::default());
    }
}

fn shutter(driving: Res<Driving>, mut cam: Query<&mut MotionBlur, With<MainCamera>>) {
    let Ok(mut blur) = cam.single_mut() else { return };
    let goal = if driving.0.is_some() { SHUTTER_DRIVING } else { SHUTTER_ON_FOOT };
    if blur.shutter_angle != goal {
        blur.shutter_angle = goal;
    }
}
