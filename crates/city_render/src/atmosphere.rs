//! El día de una ciudad con `[sky]`: color y fuerza del sol según su altura, cielo calculado (Preetham, como en el
//! `Sky` de three.js, MIT), la luz que llega de él y la bruma. Las curvas son las de Pucela (`web/js/sky.js`), así que
//! a la misma hora hay la misma luz que allí.
//!
//! Aquí solo hay cuentas y las imágenes que salen de ellas; quién sabe la hora es `city_app::weather`.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension};
use std::f32::consts::PI;

/// Exposición con la que está hecha la noche del juego (faros, farolas, ventanas). De día se cierra desde aquí.
pub const NIGHT_EV: f32 = 9.5;
/// Lo que se abre la cámara de noche, en las unidades de las curvas.
const NIGHT_EXPOSURE: f32 = 2.9;

/// De las unidades de las curvas a lux y cd/m².
pub fn unit() -> f32 {
    NIGHT_EXPOSURE * 1.2 * NIGHT_EV.exp2()
}

fn step(from: f32, to: f32, v: f32) -> f32 {
    crate::weather::smooth((v - from) / (to - from))
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Lo cerrada que está la noche con el sol a esa altura (grados), de 0 a 1.
pub fn night(elevation: f32) -> f32 {
    1.0 - step(-5.0, 4.0, elevation)
}

/// La luz de un momento.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Daylight {
    /// La luz directa es ya la de la luna.
    pub moon: bool,
    pub lux: f32,
    /// Color de esa luz, lineal.
    pub color: Vec3,
    /// Luz que echa el cielo entero sobre un suelo llano (lux).
    pub sky_lux: f32,
    /// Exposición de la cámara.
    pub ev100: f32,
    /// Color de la bruma, ya revelado, y el que toma mirando al sol, respecto a la luz directa.
    pub haze: Vec3,
    pub haze_sun: Vec3,
    /// Cuánto tapa la bruma por metro.
    pub haze_density: f32,
}

/// Bruma por color: el rojo la atraviesa mejor.
pub const HAZE_TINT: Vec3 = Vec3::new(0.75, 1.0, 1.35);

impl Daylight {
    /// `clouds` y `rain`, de 0 a 1.
    pub fn at(elevation: f32, clouds: f32, rain: f32, tune: &city_proto::sky::Tune) -> Self {
        let e = elevation;
        let moon = e < -4.0;
        let gold = 1.0 - step(4.0, 24.0, e);
        let warm = Vec3::new(1.0, 0.93, 0.84).lerp(Vec3::new(1.0, 0.72, 0.42), gold).lerp(Vec3::new(1.0, 0.42, 0.18), 1.0 - step(-1.0, 5.0, e));
        let color = if moon { Vec3::new(0.62, 0.72, 1.0) } else { warm };
        let direct = if moon { 0.16 * step(4.0, 9.0, -e) * tune.night } else { 4.2 * step(-3.0, 12.0, e) * tune.sun } * (1.0 - 0.93 * clouds);
        let ambient = mix(0.045, 1.05, step(-9.0, 26.0, e)) * (1.0 - 0.30 * clouds) * mix(tune.night, tune.ambient, step(-6.0, 4.0, e));
        let exposure = mix(NIGHT_EXPOSURE, mix(1.75, 1.34, step(3.0, 22.0, e)), step(-8.0, 6.0, e)) * (1.0 + 0.12 * clouds) * tune.exposure;
        let mut haze = Vec3::new(0.55, 0.62, 1.0).lerp(Vec3::new(0.95, 0.72, 0.66), step(-8.0, 2.0, e)).lerp(Vec3::new(0.70, 0.82, 1.0), step(3.0, 20.0, e)) * ambient * 0.30;
        let grey = haze.element_sum() / 3.0;
        haze = haze.lerp(Vec3::new(grey, grey, grey * 1.04), clouds * 0.8);
        let haze_sun = Vec3::new(1.0, 0.55, 0.25).lerp(Vec3::new(1.0, 0.90, 0.74), step(4.0, 25.0, e)) * 0.05 / color;
        let mist = 0.30 * rain;
        Self {
            moon,
            lux: direct * unit(),
            color,
            sky_lux: ambient * unit(),
            ev100: NIGHT_EV + (NIGHT_EXPOSURE / exposure.max(1e-3)).log2(),
            haze: haze * exposure,
            haze_sun: if moon { Vec3::ZERO } else { haze_sun },
            haze_density: (mix(0.00035, 0.00021, step(-2.0, 14.0, e)) * (1.0 + 1.6 * clouds) + mist * mist * 0.011) * tune.haze,
        }
    }

    /// Lo que multiplica la cámara a una luminancia.
    pub fn exposure(&self) -> f32 {
        1.0 / (1.2 * self.ev100.exp2())
    }
}

/// El aire de Preetham con el sol en un sitio: lo que hace falta para saber el color del cielo en cualquier dirección.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Air {
    pub to_sun: Vec3,
    pub rayleigh: Vec3,
    pub mie: Vec3,
    pub sun: Vec3,
}

/// Cuánto empuja la calima la luz hacia delante.
const FORWARD: f32 = 0.82;

impl Air {
    pub fn new(to_sun: Vec3) -> Self {
        let up = to_sun.y;
        let air_mass = 1.0 / (up.max(0.0).powi(2) + 0.004).sqrt();
        let strength = 1000.0 * (1.0 - (-((1.611_073_2 - up.clamp(-1.0, 1.0).acos()) / 1.5)).exp()).max(0.0);
        let sun = Vec3::new(0.3125, 1.0, 0.04375).map(|c| (-0.016 * c * air_mass).exp()) * strength;
        let fade = 1.0 - (1.0 - up.exp()).clamp(0.0, 1.0);
        let rayleigh = Vec3::new(5.804_543e-6, 1.356_291_1e-5, 3.026_590_2e-5) * (1.6 - (1.0 - fade)).max(0.0);
        // 0,434 × 0,2 × turbiedad 2 × 1e-17 × 4,079e14, por la cantidad de calima.
        let mie = Vec3::new(0.451_084, 0.681_483, 1.0) * (0.434 * 0.4 * 4.079_048e-3 * 0.004);
        Self { to_sun, rayleigh, mie, sun }
    }

    /// Color del cielo hacia `d`, sin el disco del sol, en unidades suyas. Lo mismo que `air` en `sky.wesl`.
    pub fn color(&self, d: Vec3) -> Vec3 {
        let zenith = d.y.max(0.0);
        let inverse = 1.0 / (zenith + 0.02739 / (1.0 + zenith * (18.6 + 26.0 * zenith)));
        let through = (-(self.rayleigh * 8400.0 + self.mie * 1250.0) * inverse).map(f32::exp);
        let toward = d.dot(self.to_sun);
        let turned = toward * step(-0.15, 0.0, d.y) * 0.5 + 0.5;
        let r = self.rayleigh * (3.0 / (16.0 * PI) * (1.0 + turned * turned));
        let g2 = FORWARD * FORWARD;
        let m = self.mie * ((1.0 - g2) / (4.0 * PI) / (1.0 - 2.0 * FORWARD * toward + g2).max(1e-4).powf(1.5) * step(-0.06, 0.0, d.y));
        let lit = self.sun * (r + m) / (self.rayleigh + self.mie);
        let base = (lit * (Vec3::ONE - through)).max(Vec3::ZERO);
        let low = (1.0 - self.to_sun.y).clamp(0.0, 1.0).powi(5);
        let scattered = base * base.map(f32::sqrt) * Vec3::ONE.lerp((lit * through).max(Vec3::ZERO).map(f32::sqrt), low);
        scattered * 0.04 + Vec3::new(0.0, 0.0003, 0.00075) + through * 0.004
    }
}

fn luminance(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

/// Más gris: `1` lo deja igual.
fn saturate(c: Vec3, s: f32) -> Vec3 {
    Vec3::splat(luminance(c)).lerp(c, s)
}

/// Color de la luz ambiente respecto al del cielo que se ve: la calle recibe también la de nubes y fachadas.
const AMBIENT_SATURATION: f32 = 0.22;
const OVERCAST_SATURATION: f32 = 0.12;

/// Color de una nube de buen tiempo, ya revelado: algo del sol y algo del cielo. Ajustado a las de Pucela a cuatro horas.
pub fn fair_cloud(light: &Daylight) -> Vec3 {
    let moonless = if light.moon { 0.3 } else { 1.0 };
    (light.color * light.lux * 0.088 * moonless + Vec3::new(0.8, 0.95, 1.25) * light.sky_lux * 0.29) * light.exposure()
}

/// Cuánto brilla el azul respecto a lo que saldría si él solo diera toda la luz: las nubes de buen tiempo dan el resto.
/// Medido en Pucela, a las 14 h.
const BLUE_SHARE: f32 = 0.81;

/// Lo que se ve del cielo, por cada lux que echa.
pub fn visible_gain(gain: f32, clouds: f32) -> f32 {
    gain * mix(BLUE_SHARE, 1.0, clouds)
}

/// La bruma va pegada al suelo: lo que queda de ella mirando desde `height` metros.
pub fn haze_from(height: f32) -> f32 {
    let deep = height.clamp(0.0, 400.0) * 0.0045;
    if deep < 1e-3 { 1.0 } else { (1.0 - (-deep).exp()) / deep }
}

/// Saturación del cielo a la vista.
pub fn sky_saturation(clouds: f32) -> f32 {
    mix(1.0, OVERCAST_SATURATION, clouds)
}

/// Lado de cada cara del cielo que se integra.
const SOURCE: usize = 16;
const DIFFUSE: usize = 8;
const SHARP: usize = 32;

/// Centro del texel de una cara, en el mundo: los cubos del motor van a izquierdas, con la z cambiada. Y su ángulo sólido.
fn texel(face: usize, x: usize, y: usize, side: usize) -> (Vec3, f32) {
    let at = |i: usize| (i as f32 + 0.5) / side as f32 * 2.0 - 1.0;
    let (u, v) = (at(x), at(y));
    let d = match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    };
    let long = d.length();
    (Vec3::new(d.x, d.y, -d.z) / long, 4.0 / (side * side) as f32 / long.powi(3))
}

fn texels(side: usize) -> impl Iterator<Item = (Vec3, f32)> {
    (0..6).flat_map(move |f| (0..side * side).map(move |i| texel(f, i % side, i / side, side)))
}

/// Por cuánto hay que multiplicar el cielo para que eche 1 lux sobre un suelo llano.
pub fn gain(air: &Air, clouds: f32) -> f32 {
    let s = mix(AMBIENT_SATURATION, OVERCAST_SATURATION, clouds);
    let lux: f32 = texels(SOURCE).filter(|(d, _)| d.y > 0.0).map(|(d, w)| saturate(air.color(d), s).dot(Vec3::new(0.25, 0.65, 0.10)) * d.y * w).sum();
    1.0 / lux.max(1e-9)
}

/// Las dos imágenes con que el motor alumbra lo que no ve el sol, para un cielo que echa 1 lux.
pub struct Ambient {
    pub diffuse: Image,
    pub specular: Image,
}

impl Ambient {
    /// `floor`: luz que devuelve el suelo, por cada lux de cielo.
    pub fn new(air: &Air, clouds: f32, floor: Vec3) -> Self {
        let (k, s) = (gain(air, clouds), mix(AMBIENT_SATURATION, OVERCAST_SATURATION, clouds));
        let look = |d: Vec3| if d.y < -0.015 { floor } else { saturate(air.color(d), s) * k };
        let source: Vec<(Vec3, f32, Vec3)> = texels(SOURCE).map(|(d, w)| (d, w, look(d))).collect();
        let gather = |n: Vec3, weigh: &dyn Fn(f32) -> f32| {
            let (sum, all) = source.iter().fold((Vec3::ZERO, 0.0), |(sum, all), (d, w, c)| {
                let w = w * weigh(n.dot(*d).max(0.0));
                (sum + c * w, all + w)
            });
            sum / all
        };
        let diffuse: Vec<Vec3> = texels(DIFFUSE).map(|(n, _)| gather(n, &|c| c)).collect();
        // Cada tamaño, para una rugosidad: de espejo a mate.
        let sizes: Vec<usize> = std::iter::successors(Some(SHARP), |s| (*s > 1).then_some(s / 2)).collect();
        let mips: Vec<Vec<Vec3>> = sizes.iter().enumerate().map(|(m, &side)| {
            let rough = m as f32 / (sizes.len() - 1) as f32;
            let a2 = rough.powi(4).max(2e-3);
            let lobe = move |c: f32| c * a2 / ((0.5 + 0.5 * c) * (a2 - 1.0) + 1.0).powi(2);
            texels(side).map(|(n, _)| if m == 0 { look(n) } else { gather(n, &lobe) }).collect()
        }).collect();
        Self { diffuse: cube(DIFFUSE, &[diffuse]), specular: cube(SHARP, &mips) }
    }
}

/// Un cubo con sus tamaños, de mayor a menor.
fn cube(side: usize, mips: &[Vec<Vec3>]) -> Image {
    let mut data = Vec::new();
    for face in 0..6 {
        for (m, colors) in mips.iter().enumerate() {
            let n = (side >> m).pow(2);
            for c in &colors[face * n..(face + 1) * n] {
                data.extend(c.extend(1.0).to_array().iter().flat_map(|v| half::f16::from_f32(*v).to_le_bytes()));
            }
        }
    }
    let size = Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 6 };
    let mut image = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba16Float, RenderAssetUsages::RENDER_WORLD);
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = mips.len() as u32;
    image.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mipmap_filter: ImageFilterMode::Linear, ..ImageSamplerDescriptor::linear() });
    image
}

/// Lo que devuelve la calle, por cada lux de cielo: el color medio de la ciudad al sol y a la sombra.
pub fn floor_bounce(light: &Daylight, to_sun: Vec3) -> Vec3 {
    let lit = light.lux * to_sun.y.max(0.0) * 0.55 + light.sky_lux;
    light.color * Vec3::new(1.0, 0.94, 0.84) * (lit * 0.24 / PI / light.sky_lux.max(1e-3))
}

/// El cielo que hay que pintar ahora. Solo existe en las ciudades con `[sky]`; lo escribe `city_app::weather`.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct OpenSky {
    pub air: Air,
    /// Del cielo de [`Air::color`] a lo que se ve, ya revelado.
    pub gain: f32,
    pub saturation: f32,
    /// Color de las nubes de buen tiempo, ya revelado.
    pub fair: Vec3,
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_proto::sky::Tune;

    fn sun(elevation: f32) -> Vec3 {
        Vec3::new(0.0, elevation.to_radians().sin(), elevation.to_radians().cos())
    }

    #[test]
    fn a_cube_covers_the_whole_sphere_once() {
        let all: f32 = texels(16).map(|t| t.1).sum();
        assert!((all / (4.0 * PI) - 1.0).abs() < 0.01, "{all}");
        let middle = texels(16).fold(Vec3::ZERO, |s, (d, w)| s + d * w);
        assert!(middle.length() < 1e-3);
    }

    /// Una cara boca arriba recibe del cielo lo que se le ha dicho, y una boca abajo, lo del suelo.
    #[test]
    fn the_ambient_light_is_the_one_asked_for() {
        for e in [24.0, 3.0, -12.0] {
            let floor = Vec3::new(0.10, 0.09, 0.08);
            let map = Ambient::new(&Air::new(sun(e)), 0.0, floor).diffuse;
            let data = map.data.unwrap();
            let read = |i: usize| Vec3::from_array(std::array::from_fn(|c| half::f16::from_le_bytes([data[i * 8 + c * 2], data[i * 8 + c * 2 + 1]]).to_f32()));
            // El centro de la cara cae entre cuatro puntos; uno solo mira a 10 grados de la vertical y, con el sol cerca, se nota.
            let half = DIFFUSE / 2;
            let middle = |face: usize| [half - 1, half].iter().flat_map(|y| [half - 1, half].map(|x| read((face * DIFFUSE + y) * DIFFUSE + x))).sum::<Vec3>() / 4.0;
            let up = middle(2).dot(Vec3::new(0.25, 0.65, 0.10)) * PI;
            let down = middle(3);
            assert!((up - 1.0).abs() < 0.05, "con el sol a {e}: {up}");
            assert!((down - floor).length() < 0.03, "{down}");
        }
    }

    #[test]
    fn the_cube_has_all_its_bytes() {
        let a = Ambient::new(&Air::new(sun(20.0)), 0.3, Vec3::splat(0.1));
        for i in [&a.diffuse, &a.specular] {
            let d = &i.texture_descriptor;
            let want: u32 = (0..d.mip_level_count).map(|m| 6 * (d.size.width >> m).pow(2) * 8).sum();
            assert_eq!(i.data.as_ref().unwrap().len(), want as usize);
        }
    }

    /// Los números de `web/js/sky.js`, en sus unidades.
    #[test]
    fn noon_and_night_are_those_of_pucela() {
        let noon = Daylight::at(24.0, 0.0, 0.0, &Tune::default());
        assert!((noon.lux / unit() - 4.2).abs() < 0.01 && (noon.exposure() * unit() - 1.34).abs() < 0.02, "{noon:?}");
        assert!(noon.color.distance(Vec3::new(1.0, 0.93, 0.84)) < 0.01);
        let dark = Daylight::at(-30.0, 0.0, 0.0, &Tune::default());
        assert!(dark.moon && (dark.lux / unit() - 0.16).abs() < 1e-3 && (dark.sky_lux / unit() - 0.045).abs() < 1e-3);
        assert!((dark.ev100 - NIGHT_EV).abs() < 1e-3, "de noche, la exposición con la que está hecho el juego");
    }

    #[test]
    fn the_haze_thins_out_with_height() {
        assert_eq!(haze_from(1.0e-3), 1.0);
        assert!((0..40).all(|i| haze_from(i as f32 * 5.0) >= haze_from(i as f32 * 5.0 + 5.0)));
        assert!((haze_from(45.0) - 0.906).abs() < 0.01, "lo mismo que la integral de `post.js`");
    }

    #[test]
    fn nothing_jumps_from_noon_to_midnight() {
        let at = |e: f32| Daylight::at(e, 0.0, 0.0, &Tune::default());
        for i in 0..600 {
            let (a, b) = (at(30.0 - i as f32 * 0.1), at(29.9 - i as f32 * 0.1));
            if a.moon == b.moon {
                assert!((a.lux - b.lux).abs() < 0.02 * 4.2 * unit() && (a.ev100 - b.ev100).abs() < 0.05, "{a:?} {b:?}");
            }
        }
        // El sol todavía da algo de luz cuando le toma el relevo la luna, que empieza de cero.
        assert!(at(-3.9).lux < 1.0 && at(-4.1).lux < 1.0);
    }

    #[test]
    fn the_sky_is_blue_at_noon_and_red_at_sunset() {
        let up = Air::new(sun(24.0)).color(Vec3::new(0.0, 0.9, -0.43589));
        assert!(up.z > 1.8 * up.x, "{up}");
        let dusk = Air::new(sun(1.0)).color(sun(3.0));
        assert!(dusk.x > 1.5 * dusk.z, "{dusk}");
    }
}
