//! Qué partes del mapa están puestas, en cualquier ciudad. El mapa va en cuadrados de 256 m y la distancia
//! de cada uno a quien mira dice con cuánto detalle toca tenerlo ([`level_at`], `data/carga.toml`).
//!
//! Lo que hay en un cuadrado sale de dos sitios. Uno hecho a mano ([`Districts`]) no tiene versión ligera:
//! está montado entero o, de lejos, se ve su bulto. Los montan `city_render` (decorado) y `city_app` (choques,
//! tráfico y gente); se quitan todos aquí. Uno que hace el juego con los datos del territorio tiene los tres
//! niveles y lo lleva `city_app::territory`.
//!
//! Los *datos* de la ciudad (calles, alturas, paseos) están siempre en memoria: el suelo se pisa en
//! cualquier parte y las rutas pasan por distritos dormidos. Lo que va y viene son las entidades.

use bevy_ecs::prelude::*;
use city_proto::data::loading;
use city_types::DISTRICT_SIZE_M;
use std::time::{Duration, Instant};

/// Con cuánto detalle está puesto un cuadrado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// Las casas, lisas.
    Far,
    /// Suelo, fachadas y árboles.
    Mid,
    /// Todo, también lo que para.
    Near,
}

/// Nivel que toca a `d` metros, si ahora lleva `now`. Más lejos, nada.
pub fn level_at(d: f32, now: Option<Level>) -> Option<Level> {
    let far = &loading().squares;
    [(far.near, Level::Near), (far.mid, Level::Mid), (far.far, Level::Far)].into_iter().find(|(r, l)| r.holds(d, now >= Some(*l))).map(|(_, l)| l)
}

/// Metros en planta de `p` al cuadrado con la esquina noroeste en `corner`.
pub fn gap([x, z]: [f32; 2], p: [f32; 2]) -> f32 {
    (x - p[0]).max(p[0] - x - DISTRICT_SIZE_M).max(0.0).hypot((z - p[1]).max(p[1] - z - DISTRICT_SIZE_M).max(0.0))
}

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

/// Desde dónde se mira y qué distritos hechos a mano están montados.
#[derive(Resource, Debug, Clone)]
pub struct Districts {
    /// Esquina noroeste de cada uno (x, z).
    corners: Vec<[f32; 2]>,
    state: Vec<State>,
    /// Desde dónde se mira: primero quien juega y luego la cámara, que cuando va libre no está con él.
    pub eyes: Vec<[f32; 2]>,
}

impl Districts {
    /// `corners`: esquina noroeste de cada distrito.
    pub fn new(corners: Vec<[f32; 2]>) -> Self {
        Self { state: vec![State::Asleep; corners.len()], corners, eyes: Vec::new() }
    }

    /// Metros de quien mira al cuadrado con esa esquina, sea o no de un distrito.
    pub fn gap(&self, corner: [f32; 2]) -> f32 {
        self.eyes.iter().map(|p| gap(corner, *p)).fold(f32::INFINITY, f32::min)
    }

    /// ¿Toca tenerlo montado? No hay versión ligera, así que vale la entera.
    fn due(&self, i: usize) -> bool {
        level_at(self.distance(i), (self.state[i] == State::Awake).then_some(Level::Mid)) >= Some(Level::Mid)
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
        self.gap(self.corners[i])
    }

    /// Los que hay que montar estando así, del más cercano al más lejano.
    pub fn wanted(&self) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.state.len()).filter(|i| self.state[*i] == State::Asleep && self.due(*i)).collect();
        out.sort_by(|a, b| self.distance(*a).total_cmp(&self.distance(*b)));
        out
    }

    /// El montado que más sobra.
    pub fn unwanted(&self) -> Option<usize> {
        self.awake().filter(|i| !self.due(*i)).max_by(|a, b| self.distance(*a).total_cmp(&self.distance(*b)))
    }

    /// ¿Lo pisa quien juega?
    pub fn is_underfoot(&self, i: usize) -> bool {
        self.eyes.first().is_some_and(|me| gap(self.corners[i], *me) == 0.0)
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
    let Some(mut districts) = districts else { return };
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

    /// Un nivel por distancia, y en el límite se queda el que había.
    #[test]
    fn every_square_has_the_level_of_its_distance() {
        let s = &loading().squares;
        assert_eq!([0.0, s.near.on, s.near.on + 1.0, s.mid.on + 1.0, s.far.on + 1.0].map(|d| level_at(d, None)), [Some(Level::Near), Some(Level::Near), Some(Level::Mid), Some(Level::Far), None]);
        assert_eq!(level_at(s.near.off, Some(Level::Near)), Some(Level::Near));
        assert_eq!(level_at(s.near.off + 1.0, Some(Level::Near)), Some(Level::Mid));
        assert_eq!(level_at(s.mid.off, Some(Level::Far)), Some(Level::Far));
        assert_eq!(level_at(s.far.off, Some(Level::Far)), Some(Level::Far));
    }

    /// Una ciudad pequeña no es un caso aparte: se tiene entera porque todo queda cerca.
    #[test]
    fn a_small_city_is_whole_while_it_is_near() {
        let mut d = Districts::new(grid(2, 2));
        for eye in [[1.0, 1.0], [511.0, 511.0], [256.0, 256.0]] {
            settle(&mut d, eye);
            assert_eq!(d.awake().count(), 4);
        }
        settle(&mut d, [9000.0, 9000.0]);
        assert_eq!(d.awake().count(), 0);
    }

    /// Se monta lo de alrededor, el más cercano primero, y no se quita hasta alejarse bastante más.
    #[test]
    fn a_big_city_wakes_around_the_viewer_with_hysteresis() {
        let far = loading().squares.mid;
        let mut d = Districts::new(grid(10, 8));
        d.eyes = vec![[1300.0, 1100.0]];
        assert_eq!(d.wanted()[0], 4 * 10 + 5);
        settle(&mut d, [1300.0, 1100.0]);
        let first: Vec<usize> = d.awake().collect();
        assert!(first.len() < 80 && first.iter().all(|i| d.distance(*i) <= far.on), "{first:?}");
        settle(&mut d, [1300.0 - (far.off - far.on), 1100.0]);
        assert!(first.iter().all(|i| d.is_awake(*i)), "nada se quita por moverse lo que hay de margen");
        settle(&mut d, [128.0, 128.0]);
        assert!(d.is_awake(0) && !d.is_awake(79));
    }

    /// Con la cámara libre lejos, el distrito de quien juega sigue montado.
    #[test]
    fn both_eyes_count() {
        let mut d = Districts::new(grid(10, 1));
        d.eyes = vec![[100.0, 100.0], [2400.0, 100.0]];
        let w = d.wanted();
        assert!(w.contains(&0) && w.contains(&9) && !w.contains(&5));
    }

    /// Al dormirse se va lo suyo y nada más, unas pocas cosas por fotograma.
    #[test]
    fn sleeping_takes_only_its_own_things_away() {
        let mut app = App::new();
        let mut d = Districts::new(grid(10, 1));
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
