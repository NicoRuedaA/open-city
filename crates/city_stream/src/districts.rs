//! Carga y descarga de distritos enteros. Una ciudad pequeña se monta entera al arrancar, como
//! siempre; de una grande solo están montados los distritos que se tienen alrededor.
//!
//! Este módulo decide cuáles y lleva la cuenta de lo que es de cada uno. Los montan `city_render`
//! (decorado) y `city_app` (choques, semáforos, tráfico y gente); se quitan todos aquí.
//!
//! Los *datos* de la ciudad (calles, alturas, paseos) están siempre en memoria: el suelo se pisa en
//! cualquier parte y las rutas pasan por distritos dormidos. Lo que va y viene son las entidades.

use bevy_ecs::prelude::*;
use city_types::DISTRICT_SIZE_M;
use std::time::{Duration, Instant};

/// Distancia (m) en planta de quien mira al cuadrado del distrito para montarlo, y para quitarlo.
pub const DISTRICT_LOAD_M: f32 = 384.0;
pub const DISTRICT_UNLOAD_M: f32 = 480.0;

/// Lo que se dedica en cada fotograma a montar o a quitar.
pub const DISTRICT_BUDGET: Duration = Duration::from_micros(1500);

/// Es de este distrito (su número en `City::zones`) y se quita con él. Va en las raíces: lo que
/// cuelga de ellas las sigue.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfDistrict(pub usize);

/// Un distrito acaba de quedar montado.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DistrictAwake(pub usize);

/// Un distrito se duerme: lo suyo se está quitando.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DistrictAsleep(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Asleep,
    /// A medio montar o a medio quitar.
    Changing,
    Awake,
}

/// Qué distritos están montados.
#[derive(Resource, Debug, Clone)]
pub struct Districts {
    /// Esquina noroeste de cada uno (x, z).
    corners: Vec<[f32; 2]>,
    state: Vec<State>,
    /// Desde dónde se mira: primero quien juega y luego la cámara, que cuando va libre no está con él.
    pub eyes: Vec<[f32; 2]>,
    load_m: f32,
    unload_m: f32,
    whole: bool,
}

impl Districts {
    /// `corners`: esquina noroeste de cada distrito. Si desde cualquiera de ellos se tienen a mano
    /// todos los demás, no hay nada que cargar por partes.
    pub fn new(corners: Vec<[f32; 2]>, load_m: f32) -> Self {
        let gap = |a: [f32; 2], b: [f32; 2]| ((a[0] - b[0]).abs() - DISTRICT_SIZE_M).max(0.0).hypot(((a[1] - b[1]).abs() - DISTRICT_SIZE_M).max(0.0));
        let whole = corners.iter().all(|a| corners.iter().all(|b| gap(*a, *b) <= load_m));
        Self { state: vec![State::Asleep; corners.len()], corners, eyes: Vec::new(), load_m, unload_m: load_m + DISTRICT_UNLOAD_M - DISTRICT_LOAD_M, whole }
    }

    /// ¿Está siempre la ciudad entera montada?
    pub fn whole(&self) -> bool {
        self.whole
    }

    pub fn is_awake(&self, i: usize) -> bool {
        self.state.get(i) == Some(&State::Awake)
    }

    /// ¿Nada a medio montar ni a medio quitar?
    pub fn settled(&self) -> bool {
        !self.state.contains(&State::Changing)
    }

    /// Los montados.
    pub fn awake(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.state.len()).filter(|i| self.is_awake(*i))
    }

    /// Metros en planta de quien mira al distrito.
    pub fn distance(&self, i: usize) -> f32 {
        self.eyes.iter().map(|p| self.distance_from(i, *p)).fold(f32::INFINITY, f32::min)
    }

    /// Metros en planta de `p` al distrito.
    pub fn distance_from(&self, i: usize, p: [f32; 2]) -> f32 {
        let [x, z] = self.corners[i];
        (x - p[0]).max(p[0] - x - DISTRICT_SIZE_M).max(0.0).hypot((z - p[1]).max(p[1] - z - DISTRICT_SIZE_M).max(0.0))
    }

    /// Los que hay que montar estando así, del más cercano al más lejano.
    pub fn wanted(&self) -> Vec<usize> {
        let mut out: Vec<(f32, usize)> = (0..self.state.len()).filter(|i| self.state[*i] == State::Asleep).map(|i| (self.distance(i), i)).filter(|w| self.whole || w.0 <= self.load_m).collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.into_iter().map(|w| w.1).collect()
    }

    /// El montado que más sobra.
    pub fn unwanted(&self) -> Option<usize> {
        let far = self.awake().map(|i| (self.distance(i), i)).filter(|w| !self.whole && w.0 > self.unload_m);
        far.max_by(|a, b| a.0.total_cmp(&b.0)).map(|w| w.1)
    }

    /// ¿Está montado, o a punto?
    pub fn is_near(&self, i: usize) -> bool {
        self.whole || self.distance(i) <= self.load_m
    }

    /// ¿Lo pisa quien juega?
    pub fn is_underfoot(&self, i: usize) -> bool {
        self.eyes.first().is_some_and(|me| self.distance_from(i, *me) == 0.0)
    }

    /// Los que están montados cuando se mira desde el centro del distrito `i`.
    pub fn around(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let mid = self.corners[i].map(|v| v + DISTRICT_SIZE_M / 2.0);
        (0..self.corners.len()).filter(move |k| self.whole || self.distance_from(*k, mid) <= self.load_m)
    }

    /// Empieza a montarse.
    pub fn begin(&mut self, i: usize) {
        self.state[i] = State::Changing;
    }

    /// Ya está montado.
    pub fn finish(&mut self, i: usize) {
        self.state[i] = State::Awake;
    }
}

/// Quita, poco a poco, el distrito montado que más sobra. Uno cada vez.
pub fn put_to_sleep(mut commands: Commands, districts: Option<ResMut<Districts>>, mut left: Local<Option<(usize, Vec<Entity>)>>, mut asleep: MessageWriter<DistrictAsleep>, all: Query<(Entity, &OfDistrict)>) {
    let Some(mut districts) = districts.filter(|d| !d.whole) else { return };
    if left.is_none() {
        let Some(i) = districts.unwanted() else { return };
        districts.begin(i);
        asleep.write(DistrictAsleep(i));
        *left = Some((i, all.iter().filter(|e| e.1.0 == i).map(|e| e.0).collect()));
        return;
    }
    let Some((i, list)) = &mut *left else { return };
    // Las entidades se van al acabar el sistema: se cuentan, no se cronometran. Si quien juega vuelve de un
    // salto al que se está quitando, se acaba ya: hay que montarlo otra vez.
    let batch = if districts.is_underfoot(*i) { list.len() } else { SLEEP_PER_FRAME };
    for e in list.split_off(list.len().saturating_sub(batch)) {
        commands.entity(e).try_despawn();
    }
    if list.is_empty() {
        districts.state[*i] = State::Asleep;
        *left = None;
    }
}

/// Raíces que se quitan en cada fotograma.
const SLEEP_PER_FRAME: usize = 24;

/// ¿Queda tiempo en este fotograma para otro paso?
pub fn on_budget(since: Instant) -> bool {
    since.elapsed() < DISTRICT_BUDGET
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_app::{App, Update};

    fn grid(wide: i32, tall: i32) -> Vec<[f32; 2]> {
        (0..tall).flat_map(|j| (0..wide).map(move |i| [i as f32 * DISTRICT_SIZE_M, j as f32 * DISTRICT_SIZE_M])).collect()
    }

    fn settle(d: &mut Districts, eye: [f32; 2]) {
        d.eyes = vec![eye];
        for i in d.wanted() {
            d.begin(i);
            d.finish(i);
        }
        while let Some(i) = d.unwanted() {
            d.state[i] = State::Asleep;
        }
    }

    /// Las ciudades de tres o cuatro distritos no cambian: enteras, se mire desde donde se mire.
    #[test]
    fn a_small_city_is_always_whole() {
        for corners in [grid(3, 1), grid(2, 2), grid(1, 1)] {
            let n = corners.len();
            let mut d = Districts::new(corners, DISTRICT_LOAD_M);
            assert!(d.whole());
            settle(&mut d, [9000.0, 9000.0]);
            assert_eq!(d.awake().count(), n);
        }
        assert!(!Districts::new(grid(4, 1), DISTRICT_LOAD_M).whole());
    }

    /// Se monta lo de alrededor, el más cercano primero, y no se quita hasta alejarse bastante más.
    #[test]
    fn a_big_city_wakes_around_the_viewer_with_hysteresis() {
        let mut d = Districts::new(grid(10, 8), DISTRICT_LOAD_M);
        d.eyes = vec![[1300.0, 1100.0]];
        assert_eq!(d.wanted()[0], 4 * 10 + 5);
        settle(&mut d, [1300.0, 1100.0]);
        let first: Vec<usize> = d.awake().collect();
        assert!((12..=24).contains(&first.len()), "{first:?}");
        // El borde oeste del último montado al este está a 384 m como mucho.
        settle(&mut d, [1300.0 - 90.0, 1100.0]);
        assert!(first.iter().all(|i| d.is_awake(*i)), "nada se quita por moverse 90 m");
        // Desde el centro del primero, que es desde donde cuenta `around`.
        settle(&mut d, [128.0, 128.0]);
        assert!(d.is_awake(0) && !d.is_awake(45));
        assert_eq!(d.awake().count(), d.around(0).count());
    }

    /// Con la cámara libre lejos, el distrito de quien juega sigue montado.
    #[test]
    fn both_eyes_count() {
        let mut d = Districts::new(grid(10, 1), DISTRICT_LOAD_M);
        d.eyes = vec![[100.0, 100.0], [2400.0, 100.0]];
        let w = d.wanted();
        assert!(w.contains(&0) && w.contains(&9) && !w.contains(&5));
    }

    /// Al dormirse se va lo suyo y nada más, unas pocas cosas por fotograma.
    #[test]
    fn sleeping_takes_only_its_own_things_away() {
        let mut app = App::new();
        let mut d = Districts::new(grid(10, 1), DISTRICT_LOAD_M);
        settle(&mut d, [100.0, 100.0]);
        d.eyes = vec![[800.0, 100.0]];
        app.insert_resource(d).add_message::<DistrictAsleep>().add_systems(Update, put_to_sleep);
        let mine: Vec<Entity> = (0..60).map(|_| app.world_mut().spawn(OfDistrict(0)).id()).collect();
        let other = app.world_mut().spawn(OfDistrict(1)).id();
        let nobody = app.world_mut().spawn_empty().id();
        app.update();
        app.update();
        assert!(mine.iter().any(|e| app.world().get_entity(*e).is_ok()), "no se va todo de golpe");
        for _ in 0..4 {
            app.update();
        }
        assert!(mine.iter().all(|e| app.world().get_entity(*e).is_err()));
        assert!(app.world().get_entity(other).is_ok() && app.world().get_entity(nobody).is_ok());
        assert!(!app.world().resource::<Districts>().is_awake(0) && app.world().resource::<Districts>().is_awake(1));
    }
}
