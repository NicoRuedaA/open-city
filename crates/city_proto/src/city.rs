//! Una ciudad: la carpeta `ciudades/<id>/` con todo lo que la distingue de otra (docs/CIUDADES.md).
//!
//! ```text
//! ciudades/<id>/
//!   city.toml              nombre, distritos, dónde se empieza, tiendas, encargos, tren…
//!   districts/d1_0.toml    registro de parcelas (documento 05 §5)
//!   parcels/d1_0_m01_01/   un edificio por carpeta (documento 04)
//!   streets/d1_0.toml      calles dibujadas a mano, si el distrito es `free`
//!   scenery/d1_0.toml      árboles, bancos, farolas, edificios de relleno…
//!   crowd/d1_0.toml        por dónde pasea la gente
//!   relief.toml            altura del suelo, si hay cuestas ([`crate::relief`])
//!   territorio/            el resto del municipio, si lo tiene ([`crate::territory`])
//!   models/*.glb           modelos propios de la ciudad
//!   signs/*.png            dibujos de los rótulos
//!   coches.toml            grupos de coches que cambia, si quiere ([`crate::cars`])
//! ```
//!
//! El motor no sabe nada de ninguna ciudad: todo sale de aquí. La ciudad en marcha se elige al
//! arrancar y no cambia hasta que se cierra el juego ([`current`]).

use crate::bridge::{Bridge, Deck, Span};
use crate::manifest::{FacadeStyle, FacadeTone};
use crate::relief::Relief;
use crate::territory::{Landmark, LandmarkStyle, Territory};
use crate::rooms::{self, Rooms};
use crate::underpass::{crossing, far, Dip, Tunnel, Underpass};
use city_types::{DistrictCoord, DISTRICT_SIZE_M};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// Versión del formato: sube cuando una ciudad antigua deja de valer.
pub const CITY_FORMAT: u32 = 1;
/// La que se abre si no se pide otra y está instalada.
pub const PREFERRED: &str = "palma";
/// La que viene siempre con el juego.
pub const FALLBACK: &str = "ejemplo";

/// Punto del plano (x hacia el este, z hacia el sur), en metros.
pub type Point = [f32; 2];
/// Rectángulo x0, z0, x1, z1.
pub type Rect = [f32; 4];

/// Licencias con las que se puede compartir una ciudad. `ODbL-1.0` es la de lo que sale de
/// OpenStreetMap: obliga a compartir igual los datos de esa ciudad, no el juego.
pub const LICENSES: [&str; 3] = ["CC0-1.0", "CC-BY-4.0", "ODbL-1.0"];

fn yes() -> bool {
    true
}
fn one() -> f32 {
    1.0
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

// ------------------------------------------------------------------ city.toml

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CityFile {
    pub format: u32,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub authors: Vec<String>,
    /// Una de [`LICENSES`].
    pub license: String,
    pub provenance: String,
    pub start: Start,
    /// Coche aparcado para empezar.
    #[serde(default)]
    pub car: Option<ParkedCar>,
    #[serde(rename = "district")]
    pub districts: Vec<DistrictEntry>,
    #[serde(default)]
    pub shops: Shops,
    /// Puestos con dependiente, que se pueden atracar.
    #[serde(default, rename = "store")]
    pub stores: Vec<Store>,
    #[serde(default)]
    pub jobs: Jobs,
    /// De qué cuerpo es la policía. Sin ello, sale la de siempre.
    #[serde(default)]
    pub police: Police,
    /// Dibujo propio para el minimapa. Sin él, el juego lo pinta con las calles y los edificios.
    #[serde(default)]
    pub map: Option<MapImage>,
    /// Sitios con chapa en el minimapa.
    #[serde(default, rename = "place")]
    pub places: Vec<Place>,
    #[serde(default)]
    pub train: Option<Train>,
    /// Combate de aura con su corro de público.
    #[serde(default)]
    pub show: Option<ShowPlace>,
    #[serde(default)]
    pub skyline: Option<Skyline>,
    /// Mar alrededor, en vez del suelo llano que llega al horizonte.
    #[serde(default)]
    pub sea: Option<Sea>,
    /// Bajos con muebles de verdad.
    #[serde(default, rename = "furnished")]
    pub furnished: Vec<Furnished>,
    /// Puertas que llevan de un sitio a otro.
    #[serde(default, rename = "door")]
    pub doors: Vec<Door>,
    /// Calles que pasan por debajo del suelo ([`crate::underpass`]).
    #[serde(default, rename = "underpass")]
    pub underpasses: Vec<Underpass>,
    /// Calles que pasan por encima de un río o de otra calle ([`crate::bridge`]).
    #[serde(default, rename = "bridge")]
    pub bridges: Vec<Bridge>,
    /// Calles que siguen de un distrito a otro.
    #[serde(default, rename = "link")]
    pub links: Vec<Link>,
    /// Sin líneas, un autobús recorre en orden las paradas de cada red de calles.
    #[serde(default, rename = "bus_line")]
    pub bus_lines: Vec<BusLine>,
}

/// Puerta que se cruza con la E, en los dos sentidos: de la calle a una sala y vuelta. La sala
/// puede estar en cualquier parte, también bajo tierra.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Door {
    /// Como se dice al llegar: «la Catedral».
    pub name: String,
    pub outside: DoorSide,
    pub inside: DoorSide,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DoorSide {
    /// Dónde se ponen los pies: `[x, altura, z]`. La altura, desde el suelo de ahí.
    pub at: [f32; 3],
    /// Hacia dónde se mira al aparecer aquí.
    pub towards: Point,
}

/// Une dos finales de calle: los coches siguen de largo en vez de dar la vuelta. Los distritos unidos
/// comparten una sola red de tráfico.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub from: LinkEnd,
    pub to: LinkEnd,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkEnd {
    pub district: [i32; 2],
    /// Nudo de ese distrito, al final de su calle.
    pub node: String,
}

/// Recorrido cerrado: de la última parada se vuelve a la primera.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusLine {
    pub name: String,
    /// Autobuses que la recorren a la vez.
    pub buses: usize,
    /// Nombres de las paradas, en orden.
    pub stops: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Start {
    pub at: Point,
    /// Hacia dónde se mira al empezar.
    #[serde(default)]
    pub look_at: Option<Point>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParkedCar {
    pub at: Point,
    /// Hacia dónde apunta el morro.
    pub towards: Point,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistrictKind {
    /// Calles en cuadrícula, que pone el juego.
    Grid,
    /// Calles dibujadas a mano (`streets/`).
    Free,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistrictEntry {
    /// Cada distrito mide 256 × 256 m: el `[1, 0]` va de x 256 a 512 y de z 0 a 256.
    pub at: [i32; 2],
    pub kind: DistrictKind,
    /// Coches que circulan.
    pub cars: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shops {
    /// Taller: se entra en coche.
    #[serde(default)]
    pub garage: Option<Point>,
    /// Armería: se entra a pie.
    #[serde(default)]
    pub guns: Option<Point>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Store {
    pub name: String,
    /// Donde está el mostrador.
    pub at: Point,
    /// Hacia dónde mira el dependiente: por ahí se le compra, o se le atraca.
    pub towards: Point,
    /// Es un quiosco: tiene los periódicos de `prensa/`, que se leen gratis.
    #[serde(default)]
    pub press: bool,
}

/// Nivel de búsqueda desde el que llegan refuerzos: el mismo que el de los controles con furgones.
pub const BACKUP_LEVEL: u8 = 4;

/// Uniformes por su nombre, el que lleve la gente de `assets/npcs` en `uniform`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Police {
    /// Quien pasea y quien acude primero.
    #[serde(default)]
    pub patrol: Option<String>,
    /// Quien llega con [`BACKUP_LEVEL`] estrellas o más. Sin él, los mismos.
    #[serde(default)]
    pub backup: Option<String>,
}

impl Police {
    /// El uniforme de quien acude con ese nivel de búsqueda.
    pub fn uniform(&self, level: u8) -> Option<&str> {
        let backup = self.backup.as_deref().filter(|_| level >= BACKUP_LEVEL);
        backup.or(self.patrol.as_deref())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Jobs {
    /// Llevar un coche.
    #[serde(default)]
    pub delivery: Option<Point>,
    /// Contrarreloj.
    #[serde(default)]
    pub race: Option<Race>,
    /// Aguantar con la policía detrás.
    #[serde(default)]
    pub survive: Option<Point>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Race {
    pub at: Point,
    /// Aros en orden; se ajustan al carril más cercano.
    pub lap: Vec<Point>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    /// Dibujo de `assets/ui/<icon>.png`.
    pub icon: String,
    pub at: Point,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapImage {
    /// PNG en la carpeta de la ciudad, con el norte arriba.
    pub image: String,
    /// Lo que cubre.
    pub area: Rect,
}

/// Tren que va y viene por una vía recta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Train {
    pub from: Point,
    pub to: Point,
    /// Paradas del centro del tren, en metros desde `from`, en orden; al acabar vuelve a empezar.
    pub stops: Vec<TrainStop>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrainStop {
    pub at_m: f32,
    pub wait_s: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShowPlace {
    pub at: Point,
    /// Hacia donde queda abierto el corro: por ahí llega el jugador.
    pub open: Point,
}

/// Mar hasta el horizonte. La costa y lo que asoma de él lo ponen los modelos de la ciudad.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sea {
    /// Altura del agua (m): negativa, por debajo de los muelles.
    pub level: f32,
}

/// `territorio/municipio.toml`: lo que cambia en la ciudad cuando se juega con todo su municipio.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extent {
    /// Distritos que se quitan: su sitio lo ocupa lo de verdad.
    #[serde(default)]
    pub without: Vec<[i32; 2]>,
    #[serde(default)]
    pub sea: Option<Sea>,
    #[serde(default)]
    pub car: Option<ParkedCar>,
    /// Coches que circulan alrededor de quien juega.
    pub cars: usize,
    /// Gente que pasea a su alrededor.
    pub people: usize,
    /// Las calles y plazas de piedra, de losas claras en hiladas rectas en vez de las grises.
    #[serde(default)]
    pub pale_slabs: bool,
    /// Calles de los distritos a mano que siguen en el territorio.
    #[serde(default, rename = "exit")]
    pub exits: Vec<Exit>,
    /// Sitios con chapa en el minimapa.
    #[serde(default, rename = "place")]
    pub places: Vec<Place>,
    /// Edificios con fachada propia.
    #[serde(default, rename = "landmark")]
    pub landmarks: Vec<LandmarkFile>,
    /// Barcos entre dos muelles: como una puerta, con `outside` en la ciudad e `inside` en la isla, que le
    /// da el nombre.
    #[serde(default, rename = "boat")]
    pub boats: Vec<Door>,
}

/// Edificio que se reconoce: en vez de la fachada del generador lleva una de su estilo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandmarkFile {
    pub name: String,
    /// Referencias catastrales, como salen en las teselas.
    pub references: Vec<String>,
    pub style: LandmarkStyle,
    /// Metros por planta.
    #[serde(default = "storey")]
    pub storey: f32,
    /// Lo mínimo que mide cada cuerpo (m).
    #[serde(default)]
    pub least: f32,
}

fn storey() -> f32 {
    3.2
}

/// Final de una calle dibujada a mano que continúa en el territorio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exit {
    pub district: [i32; 2],
    /// Nudo de su mapa de calles.
    pub node: String,
}

/// Lo que se ve a lo lejos: casas hasta el horizonte y montes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skyline {
    /// Zona ya construida, con margen: ahí no se pone ninguna casa.
    pub built: Rect,
    /// Hasta dónde llegan las casas.
    pub reach: Rect,
    /// Centro de los montes y las torres.
    pub center: Point,
    #[serde(default = "yes")]
    pub hills: bool,
    /// Avenida que sigue hacia el horizonte: dónde acaba la de verdad y su dirección.
    #[serde(default)]
    pub avenue: Option<SkylineAvenue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkylineAvenue {
    pub from: Point,
    pub direction: Point,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Furnished {
    pub parcel: String,
    pub room: Room,
    /// Centro de la parcela.
    pub center: Point,
    /// Giro de la parcela según su `facing`: norte 0, oeste 90, sur 180, este -90.
    pub yaw_deg: f32,
    /// Hueco libre x0, x1, z0, z1, medido desde el centro con la fachada hacia −z.
    #[serde(default)]
    pub rect: Option<[f32; 4]>,
    /// Trozo de encimera que queda bajo una ventana.
    #[serde(default)]
    pub window: Option<[f32; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Room {
    /// Cocina y baño.
    KitchenAndBath,
    /// Salón de la habitación piloto (casas que miran al sur).
    LivingRoom,
}

// ------------------------------------------------------------------- streets/

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreetMap {
    /// Cruces, esquinas y finales de calle.
    #[serde(rename = "node")]
    pub nodes: Vec<Node>,
    /// El suelo lo trae un modelo: ni calzada, ni aceras, ni rayas. Coches y gente van igual.
    #[serde(default)]
    pub hidden: bool,
    #[serde(rename = "street")]
    pub streets: Vec<Street>,
    #[serde(default, rename = "bus_stop")]
    pub bus_stops: Vec<BusStopPlace>,
    /// Cerca de dónde sale el taxi.
    #[serde(default)]
    pub taxi: Option<Point>,
    /// Aceras: cada manzana es la lista de sus esquinas.
    #[serde(rename = "block")]
    pub blocks: Vec<Block>,
    /// Contornos de la calzada, que va por debajo de las aceras. Sin esto llena el cuadrado del
    /// distrito; hace falta donde parte del distrito es agua.
    #[serde(default)]
    pub ground: Vec<Vec<Point>>,
    /// Pasos de peatones.
    #[serde(default)]
    pub crossings: Vec<Rect>,
    /// Rayas discontinuas del centro: x0, z0, x1, z1. Sin esto se pintan en las calles de un
    /// carril por sentido.
    #[serde(default)]
    pub center_lines: Vec<Rect>,
    #[serde(default)]
    pub avenue: Option<Avenue>,
    /// Remiendos y manchas de la calzada. Sin esto se reparten solos por los carriles.
    #[serde(default)]
    pub wear: Option<Wear>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub at: Point,
    /// Con semáforo.
    #[serde(default)]
    pub lights: bool,
    /// Glorieta: radio (m) por el que se da la vuelta. Los carriles se quedan cortos antes del anillo,
    /// y quien llega cede el paso.
    #[serde(default)]
    pub roundabout: Option<f32>,
    /// Final de calle que entra en la glorieta de otro nudo sin apuntar a su centro.
    #[serde(default)]
    pub arm_of: Option<String>,
    /// Al final de una avenida con semáforo, todos los carriles pueden dar la vuelta, y no solo el de
    /// dentro.
    #[serde(default)]
    pub turn_back: bool,
}

/// Calle que pasa por varios nudos, de dos sentidos si no dice otra cosa.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Street {
    pub name: String,
    /// Nudos por los que pasa, en orden.
    pub through: Vec<String>,
    /// Metros que se queda corto el carril antes de cada nudo: donde paran los coches.
    pub stop_before: Vec<f32>,
    /// Distancia de cada carril al centro de la calle, del de dentro al de fuera.
    pub lanes: Vec<f32>,
    /// Un solo sentido, el de `through`. `lanes` va entonces de izquierda a derecha: 0 es el centro de la
    /// calle y lo negativo queda a su izquierda.
    #[serde(default)]
    pub one_way: bool,
    /// Carriles del sentido contrario al de `through`, contados hacia su propia derecha, cuando no son
    /// los mismos que los de `lanes`.
    #[serde(default)]
    pub lanes_back: Vec<f32>,
    /// Velocidad (m/s).
    pub speed: f32,
    /// Sitio libre a izquierda y derecha de cada carril para rodear algo parado (m).
    #[serde(default)]
    pub room: Vec<[f32; 2]>,
    /// Lo mismo para los carriles de `lanes_back`.
    #[serde(default)]
    pub room_back: Vec<[f32; 2]>,
    /// Va por un paso inferior: donde lo hay, sus coches circulan por debajo.
    #[serde(default)]
    pub below: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusStopPlace {
    /// Para nombrarla en una línea.
    #[serde(default)]
    pub name: Option<String>,
    pub street: String,
    /// Tramo de la calle: 0 es el que va del primer nudo al segundo.
    pub section: usize,
    /// En sentido contrario al de la lista de nudos.
    #[serde(default)]
    pub backwards: bool,
    pub at: Point,
}

/// Manzana: esquinas en orden. Los dos últimos números redondean la esquina: metros que se comen
/// del lado de llegada y del de salida (0, esquina viva).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    pub name: String,
    pub corners: Vec<[f32; 4]>,
}

/// Avenida ancha con mediana, de oeste a este. Lo que va «en x» se mide sobre su eje.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Avenue {
    /// Calle de `street` que va por ella.
    pub street: String,
    /// Eje, de oeste a este.
    pub axis: Vec<Point>,
    pub half_width: f32,
    pub half_median: f32,
    /// Trozos de mediana entre pasos y cruces: x inicial y final.
    pub islands: Vec<[f32; 2]>,
    /// Pasos de peatones: x del centro.
    pub crossings: Vec<f32>,
    pub crossing_half: f32,
    /// Cruces: ahí no hay rayas.
    pub junctions: Vec<[f32; 2]>,
    /// Desde y hasta dónde hay rayas de carril.
    pub lines: [f32; 2],
    /// Hasta dónde llega la raya del borde.
    pub edge_until: f32,
    /// Rayado de las puntas de la mediana: x inicial, x final y hacia dónde se abre (1 este, -1 oeste).
    #[serde(default)]
    pub noses: Vec<[f32; 3]>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wear {
    /// Remiendos oscuros: x, z, dirección x, dirección z, largo, ancho, capa.
    #[serde(default)]
    pub dark: Vec<[f32; 7]>,
    /// Remiendos claros.
    #[serde(default)]
    pub light: Vec<[f32; 7]>,
    /// Tapas de alcantarilla: x, z, dirección x, dirección z.
    #[serde(default)]
    pub covers: Vec<[f32; 4]>,
    /// Manchas de aceite, grietas y frenazos.
    #[serde(default)]
    pub stains: Vec<Stain>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stain {
    pub kind: StainKind,
    pub at: Point,
    pub dir: Point,
    /// Largo y ancho.
    pub size: [f32; 2],
    /// Cuál de los dibujos de esa mancha.
    #[serde(default)]
    pub variant: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StainKind {
    Oil,
    Crack,
    Skid,
}

// ------------------------------------------------------------------- scenery/

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenery {
    #[serde(default, rename = "group")]
    pub groups: Vec<Group>,
    /// Charcos cuando llueve, fuera de la calzada.
    #[serde(default)]
    pub puddles: Vec<Point>,
    /// Manchas de las aceras.
    #[serde(default)]
    pub grime: Option<Grime>,
    /// Sitios donde el suelo baja: un río, un foso.
    #[serde(default, rename = "hollow")]
    pub hollows: Vec<Hollow>,
}

/// Hueco del suelo, con paredes verticales. Quita el suelo que tenga encima, también fuera del
/// distrito.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hollow {
    pub corners: Vec<Point>,
    /// Altura del fondo, desde la cota 0 de la ciudad: negativa. No sigue las cuestas.
    pub floor: f32,
    /// Material de las paredes.
    pub wall: Finish,
}


/// Cuántas manchas se reparten, y por dónde.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grime {
    pub area: Rect,
    pub damp: usize,
    pub gum: usize,
    pub cracks: usize,
    pub leaves: usize,
}

/// Piezas que van juntas. El nombre es solo para entenderse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub name: String,
    /// Altura del suelo en el que se apoyan, desde la cota 0 de la ciudad, si no es el terreno: la terraza o la
    /// placeta que trae un modelo.
    #[serde(default)]
    pub floor: Option<f32>,
    pub pieces: Vec<Piece>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Species {
    Green,
    Dark,
    Silver,
    Lime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    North,
    South,
    East,
    West,
}

/// Materiales para suelos y cajas sueltas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Finish {
    /// Acera gris lisa.
    Pavement,
    /// Baldosa de acera, clara y oscura.
    Tile,
    DarkTile,
    /// Losas grandes de pizarra.
    Slate,
    /// Ladrillo rojo de acera.
    RedTile,
    Asphalt,
    Stone,
    Sandstone,
    Wood,
    Iron,
    White,
    Soil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaterLook {
    /// Turbia, con corriente.
    River,
    /// Clara y revuelta por los chorros; de noche la alumbran por debajo.
    Fountain,
    /// Clara, sin chorros ni luces: una piscina.
    Pool,
}

/// Una franja más alta que esto (m) para a la gente y a los coches; las demás solo se ven.
pub const SOLID_STRIP_M: f32 = 0.3;

/// Trozo de fachada distinto en un edificio de relleno.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrontPart {
    /// Desde y hasta dónde, sobre el lado (x si mira al norte o al sur; z si al este o al oeste).
    pub from: f32,
    pub to: f32,
    pub style: FacadeStyle,
    pub tone: FacadeTone,
}

/// Caja que para a coches y personas: centro y tamaño, medidos desde el pie del modelo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolidBox {
    pub center: [f32; 3],
    pub size: [f32; 3],
    /// Giro propio, además del que lleve el modelo.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub yaw_deg: f32,
    /// Lo que sube hacia su +x, antes de girarla: una escalera es una sola caja inclinada.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tilt_deg: f32,
}

/// Punto del plano girado `deg` grados, como gira un modelo.
fn turned([x, z]: Point, deg: f32) -> Point {
    let (s, c) = deg.to_radians().sin_cos();
    [x * c + z * s, z * c - x * s]
}

impl SolidBox {
    /// ¿Tapa la caja el punto `p` del plano, con el modelo puesto en `at`?
    pub fn covers(&self, at: Point, model_yaw_deg: f32, scale: f32, p: Point) -> bool {
        let q = turned([p[0] - at[0], p[1] - at[1]], -model_yaw_deg);
        let q = turned([q[0] / scale - self.center[0], q[1] / scale - self.center[2]], -self.yaw_deg);
        q[0].abs() < self.size[0] / 2.0 && q[1].abs() < self.size[2] / 2.0
    }

    /// Metros de la caja al punto `p` de la ciudad, con el modelo puesto en `at` a la altura `y`.
    pub fn distance(&self, at: Point, y: f32, model_yaw_deg: f32, scale: f32, p: [f32; 3]) -> f32 {
        let q = turned([p[0] - at[0], p[2] - at[1]], -model_yaw_deg);
        let q = turned([q[0] / scale - self.center[0], q[1] / scale - self.center[2]], -self.yaw_deg);
        let (up, (s, c)) = ((p[1] - y) / scale - self.center[1], self.tilt_deg.to_radians().sin_cos());
        let q = [q[0] * c + up * s, up * c - q[0] * s, q[1]];
        let past = [0, 1, 2].map(|k| (q[k].abs() - self.size[k] / 2.0).max(0.0));
        (past[0] * past[0] + past[1] * past[1] + past[2] * past[2]).sqrt() * scale
    }
}

/// Lo que se puede colocar. `at` es el sitio (x, z); `yaw_deg`, el giro en grados.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Piece {
    // --- vegetación
    /// Ficus. `variant` cambia la forma y un poco el tamaño.
    Ficus {
        at: Point,
        #[serde(default)]
        variant: usize,
        #[serde(default = "one")]
        scale: f32,
    },
    Palm {
        at: Point,
        height: f32,
        /// Anchura de la copa: 1 es la de una datilera; una canaria pasa de 1,3.
        #[serde(default = "one")]
        crown: f32,
    },
    PlaneTree { at: Point, height: f32 },
    /// Mata baja suelta.
    Bush {
        at: Point,
        #[serde(default)]
        variant: usize,
        #[serde(default)]
        yaw_deg: f32,
    },
    Hedge { from: Point, to: Point, width: f32, height: f32, species: Species },
    Planter {
        at: Point,
        #[serde(default)]
        yaw_deg: f32,
        #[serde(default)]
        flower: bool,
    },
    /// Parque con hierba que se gasta junto a los caminos y al pie de los árboles.
    Park {
        ground: Rect,
        lawns: Vec<Rect>,
        /// Franja embaldosada (x inicial y final) por donde no hay hierba.
        #[serde(default)]
        promenade: Option<[f32; 2]>,
        #[serde(default)]
        paths: Vec<Vec<Point>>,
        #[serde(default)]
        path_width: f32,
        /// Sitios sin briznas (zonas infantiles…).
        #[serde(default)]
        no_grass: Vec<Rect>,
        /// Calvas de tierra: x, z, radio en x y radio en z.
        #[serde(default)]
        bald: Vec<[f32; 4]>,
        /// Donde no llega el riego: x, z y radio.
        #[serde(default)]
        dry: Vec<[f32; 3]>,
    },

    // --- mobiliario
    Bench {
        at: Point,
        #[serde(default)]
        yaw_deg: f32,
    },
    Lamp { at: Point },
    MastLamp { at: Point },
    Bin { at: Point },
    Bollard { at: Point },
    /// Mesa con sillas de una terraza.
    Terrace {
        at: Point,
        #[serde(default)]
        yaw_deg: f32,
        #[serde(default)]
        umbrella: bool,
    },
    /// Marquesina de autobús; con giro 0, el frente mira al sur.
    BusShelter {
        at: Point,
        #[serde(default)]
        yaw_deg: f32,
    },
    Clock { at: Point },
    Kiosk { at: Point },
    /// Caseta blanca con tejado.
    Cabin {
        at: Point,
        #[serde(default)]
        yaw_deg: f32,
    },
    Playground { at: Point },
    /// Monumento con estanque, barandilla y estatuas; con jardín si `garden`.
    Monument {
        at: Point,
        #[serde(default = "yes")]
        garden: bool,
        /// Dibujos de las letras de la cara sur y de la cara norte.
        #[serde(default)]
        lettering: Option<[String; 2]>,
    },

    // --- suelos y cajas
    Floor { area: Rect, top: f32, thickness: f32, finish: Finish },
    Paving { corners: Vec<Point>, top: f32, thickness: f32, finish: Finish },
    Strip { from: Point, to: Point, width: f32, y: f32, height: f32, finish: Finish },
    /// Bloque macizo: `center` a media altura.
    Block { center: [f32; 3], size: [f32; 3], finish: Finish },

    // --- edificios sin interior
    /// Edificio de relleno con fachadas por los cuatro lados.
    Building {
        at: Point,
        /// Ancho (x) y fondo (z).
        size: Point,
        height: f32,
        style: FacadeStyle,
        tone: FacadeTone,
        /// Tejado de teja o azotea.
        #[serde(default)]
        tiled: bool,
        /// Cambia los colores del tejado y lo que hay en la azotea.
        #[serde(default)]
        variant: usize,
        /// Lados que se ven de cerca: con todo el detalle y rompibles.
        #[serde(default)]
        detailed: Vec<Side>,
        /// Lados pegados a otra casa: sin ventanas.
        #[serde(default)]
        party_walls: Vec<Side>,
        /// Lado partido en varias casas, y cuáles.
        #[serde(default)]
        split: Option<SplitFront>,
    },
    /// Edificio de esquina redonda que mira al noreste.
    CurvedBuilding { at: Point },
    /// Torre de cristal con bloque bajo al lado y locales.
    GlassTower { at: Point },
    /// Pabellón de teja con local: `at` es el centro de la fachada sur.
    Pavilion { at: Point, shop: Shop },
    /// Gran marquesina en abanico con acceso acristalado.
    FanCanopy {
        at: Point,
        #[serde(default)]
        sign: Option<String>,
    },
    /// Estación de tren de 14 × 72 m, de norte a sur, con andén cubierto al este.
    Station {
        at: Point,
        #[serde(default)]
        sign: Option<String>,
    },
    /// Vía de norte a sur.
    RailTrack { from: Point, to: Point },
    /// Rótulo con sus soportes sobre una cornisa que mira al sur.
    RoofSign { at: Point, y: f32, width: f32, sign: String },

    // --- modelos propios
    /// Modelo `models/<file>` de la ciudad, con el origen en el suelo y en metros.
    Model {
        file: String,
        at: Point,
        #[serde(default, skip_serializing_if = "is_zero")]
        y: f32,
        #[serde(default)]
        yaw_deg: f32,
        #[serde(default = "one")]
        scale: f32,
        /// `y` cuenta desde la cota 0 de la ciudad y no desde el suelo de su sitio. Para modelos
        /// grandes que ya traen sus cuestas.
        #[serde(default)]
        absolute: bool,
        /// Metros a partir de los que deja de verse cada una de sus mallas (0, se ve siempre).
        #[serde(default, skip_serializing_if = "is_zero")]
        hide_beyond: f32,
        /// Decorado de fondo: no da sombra.
        #[serde(default)]
        backdrop: bool,
        /// Versión sencilla de su distrito entero: solo se ve mientras no está montado.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        stand_in: bool,
        /// Cajas que chocan. Sin ellas se atraviesa.
        #[serde(default)]
        solid: Vec<SolidBox>,
        /// Lo que sube y baja, si flota (m).
        #[serde(default, skip_serializing_if = "is_zero")]
        bob: f32,
    },

    // --- agua, telas y luces
    /// Lámina de agua. En un río (`look = "river"`), `y` cuenta desde la cota 0 de la ciudad.
    /// `color`, solo en un río: el suyo en vez del turbio de siempre, lineal, de 0 a 1.
    Water {
        corners: Vec<Point>,
        y: f32,
        look: WaterLook,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<[f32; 3]>,
    },
    /// Chorros de una fuente. Cada uno: de dónde sale (x, altura, z), a qué velocidad (x, arriba,
    /// z, en m/s), a qué altura acaba, su ancho y lo que se abre por segundo.
    Jets { streams: Vec<[f32; 9]> },
    /// Bandera que ondea: `at` e `y`, donde se ata arriba; `size`, largo y alto; `stripes`, sus
    /// franjas de arriba abajo, con color y parte del alto.
    Flag {
        at: Point,
        y: f32,
        size: [f32; 2],
        #[serde(default)]
        yaw_deg: f32,
        stripes: Vec<([f32; 3], f32)>,
    },
    /// Luz suelta. Con `towards` es un foco; sin él, una bombilla. Solo de noche, salvo `always`.
    Light {
        at: Point,
        y: f32,
        /// Lúmenes.
        lumens: f32,
        /// Hasta dónde llega (m).
        range: f32,
        #[serde(default)]
        towards: Option<[f32; 3]>,
        /// Apertura del foco, de lado a lado.
        #[serde(default = "wide")]
        angle_deg: f32,
        #[serde(default = "warm")]
        color: [f32; 3],
        #[serde(default)]
        always: bool,
    },
}

fn wide() -> f32 {
    60.0
}
/// Blanco cálido de farola.
fn warm() -> [f32; 3] {
    [1.0, 0.80, 0.54]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitFront {
    pub side: Side,
    pub parts: Vec<FrontPart>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shop {
    Cafe,
    Bakery,
    Bookshop,
}

impl Piece {
    /// Lo que tiene que ir en la acera: nombre para los avisos, sitio y metros hasta el bordillo.
    pub fn rooted(&self) -> Option<(&'static str, Point, f32)> {
        Some(match self {
            Piece::Ficus { at, .. } => ("ficus", *at, 1.6),
            Piece::Palm { at, .. } => ("palm", *at, 1.6),
            Piece::PlaneTree { at, .. } => ("plane_tree", *at, 1.6),
            Piece::Planter { at, .. } => ("planter", *at, 1.6),
            Piece::MastLamp { at } => ("mast_lamp", *at, 1.6),
            Piece::Cabin { at, .. } => ("cabin", *at, 1.6),
            Piece::Bench { at, .. } => ("bench", *at, 0.0),
            Piece::Lamp { at } => ("lamp", *at, 0.0),
            Piece::Bin { at } => ("bin", *at, 0.0),
            Piece::Bollard { at } => ("bollard", *at, 0.0),
            Piece::Terrace { at, .. } => ("terrace", *at, 0.0),
            Piece::BusShelter { at, .. } => ("bus_shelter", *at, 0.0),
            Piece::Clock { at } => ("clock", *at, 0.0),
            Piece::Kiosk { at } => ("kiosk", *at, 0.0),
            _ => return None,
        })
    }

    /// Punto cuya altura manda en toda la pieza, si se monta de una vez y queda a nivel aunque el
    /// suelo tenga cuesta (un edificio, un banco). `None`: se tiende sobre el suelo o, como los
    /// modelos, se coloca sola.
    pub fn stands_on(&self) -> Option<Point> {
        Some(match self {
            Piece::Park { .. } | Piece::Hedge { .. } | Piece::Floor { .. } | Piece::Paving { .. } | Piece::Strip { .. } | Piece::RailTrack { .. } | Piece::Model { .. } => return None,
            Piece::Water { .. } | Piece::Jets { .. } | Piece::Flag { .. } | Piece::Light { .. } => return None,
            Piece::Block { center: [x, _, z], .. } => [*x, *z],
            Piece::Ficus { at, .. }
            | Piece::Palm { at, .. }
            | Piece::PlaneTree { at, .. }
            | Piece::Bush { at, .. }
            | Piece::Planter { at, .. }
            | Piece::Bench { at, .. }
            | Piece::Lamp { at }
            | Piece::MastLamp { at }
            | Piece::Bin { at }
            | Piece::Bollard { at }
            | Piece::Terrace { at, .. }
            | Piece::BusShelter { at, .. }
            | Piece::Clock { at }
            | Piece::Kiosk { at }
            | Piece::Cabin { at, .. }
            | Piece::Playground { at }
            | Piece::Monument { at, .. }
            | Piece::Building { at, .. }
            | Piece::CurvedBuilding { at }
            | Piece::GlassTower { at }
            | Piece::Pavilion { at, .. }
            | Piece::FanCanopy { at, .. }
            | Piece::Station { at, .. }
            | Piece::RoofSign { at, .. } => *at,
        })
    }
}

// --------------------------------------------------------------------- crowd/

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crowd {
    #[serde(default, rename = "route")]
    pub routes: Vec<WalkRoute>,
}

/// Paseo cerrado: del último punto se vuelve al primero.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WalkRoute {
    pub name: String,
    #[serde(default)]
    pub points: Vec<Point>,
    /// En vez de puntos, un óvalo.
    #[serde(default)]
    pub ring: Option<Ring>,
    #[serde(default, rename = "pause")]
    pub pauses: Vec<Pause>,
    /// Gente repartida por el paseo.
    #[serde(default)]
    pub walkers: usize,
    /// Gente en un sitio concreto del recorrido.
    #[serde(default, rename = "walker")]
    pub placed: Vec<Walker>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ring {
    pub center: Point,
    pub radii: Point,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pause {
    /// Número del punto (empezando por 0) donde se paran.
    pub point: usize,
    pub seconds: f32,
    /// Hacia dónde miran: 0 al sur, 90 al este, 180 al norte.
    pub facing_deg: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Walker {
    /// Parte del recorrido, de 0 a 1.
    pub at: f32,
    #[serde(default)]
    pub police: bool,
    /// Persona concreta de `assets/npcs`, por su carpeta.
    #[serde(default)]
    pub who: Option<String>,
}

// ----------------------------------------------------------------- la ciudad

#[derive(Debug, Clone, PartialEq)]
pub struct Zone {
    pub coord: DistrictCoord,
    pub kind: DistrictKind,
    pub cars: usize,
    /// Solo en los distritos `free`.
    pub streets: Option<StreetMap>,
    /// Nudos de `streets` donde la calle sigue en otro distrito ([`Link`]).
    pub open: Vec<usize>,
    pub scenery: Scenery,
    pub crowd: Crowd,
}

impl Zone {
    /// x0, z0, x1, z1.
    pub fn rect(&self) -> Rect {
        district_rect(self.coord)
    }

    pub fn is_free(&self) -> bool {
        self.kind == DistrictKind::Free
    }

    /// Un distrito sin tráfico: `free` y con la lista de calles vacía. En un municipio puede ir encima de una
    /// tesela, para ponerle lo que el programa no hace: monumentos, tiendas, encargos.
    pub fn is_quiet(&self) -> bool {
        self.streets.as_ref().is_some_and(|m| m.streets.is_empty())
    }

    /// Todas las piezas en orden.
    pub fn pieces(&self) -> impl Iterator<Item = &Piece> {
        self.placed().map(|(p, _)| p)
    }

    /// Todas las piezas en orden, con la altura en la que se apoyan si no es el terreno.
    pub fn placed(&self) -> impl Iterator<Item = (&Piece, Option<f32>)> {
        self.scenery.groups.iter().flat_map(|g| g.pieces.iter().map(|p| (p, g.floor)))
    }
}

pub fn district_rect(d: DistrictCoord) -> Rect {
    let (x, z) = (d.x as f32 * DISTRICT_SIZE_M, d.z as f32 * DISTRICT_SIZE_M);
    [x, z, x + DISTRICT_SIZE_M, z + DISTRICT_SIZE_M]
}

#[derive(Debug, Clone, PartialEq)]
pub struct City {
    /// Nombre de su carpeta.
    pub id: String,
    pub root: PathBuf,
    pub file: CityFile,
    pub zones: Vec<Zone>,
    /// Sin él, la ciudad es llana.
    pub relief: Option<Relief>,
    /// El municipio alrededor de los distritos dibujados a mano.
    pub territory: Option<Arc<Territory>>,
    pub extent: Option<Extent>,
    /// Los de `file.underpasses`, con sus cuentas hechas.
    pub tunnels: Vec<Tunnel>,
    /// Los de `file.bridges`, igual.
    pub spans: Vec<Span>,
    /// Casas con interior del decorado ([`crate::rooms`]).
    pub rooms: Vec<rooms::Room>,
    /// Distritos que comparten red de tráfico, de menor a mayor. Sin enlaces, uno por red.
    pub networks: Vec<Vec<usize>>,
}

/// ¿Está el punto dentro del contorno?
fn within(outline: &[Point], p: Point) -> bool {
    edges(outline).filter(|[a, b]| (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])).count() % 2 == 1
}

fn edges(outline: &[Point]) -> impl Iterator<Item = [Point; 2]> + '_ {
    (0..outline.len()).map(|i| [outline[i], outline[(i + 1) % outline.len()]])
}

/// Junta los distritos que se tocan por algún enlace. Uno sin calles va con la red del más cercano que las
/// tenga: es la que atiende a quien esté en él. Si no las tiene ninguno, van todos juntos: las calles son las
/// del municipio, que es una sola red.
fn networks(zones: &[Zone], links: &[Link]) -> Vec<Vec<usize>> {
    let mut group: Vec<usize> = (0..zones.len()).collect();
    let index = |e: &LinkEnd| zones.iter().position(|z| [z.coord.x, z.coord.z] == e.district);
    let linked = links.iter().filter_map(|l| Some((index(&l.from)?, index(&l.to)?)));
    let lent = (0..zones.len()).filter(|i| zones[*i].is_quiet()).map(|i| {
        let far = |o: usize| (zones[i].coord.x - zones[o].coord.x).pow(2) + (zones[i].coord.z - zones[o].coord.z).pow(2);
        (i, (0..zones.len()).filter(|o| !zones[*o].is_quiet()).min_by_key(|o| far(*o)).unwrap_or(0))
    });
    for (a, b) in linked.chain(lent) {
        let (keep, drop) = (group[a].min(group[b]), group[a].max(group[b]));
        group.iter_mut().filter(|g| **g == drop).for_each(|g| *g = keep);
    }
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (i, g) in group.iter().enumerate() {
        match out.iter_mut().find(|n| n[0] == *g) {
            Some(n) => n.push(i),
            None => out.push(vec![i]),
        }
    }
    out
}

impl City {
    /// Abre una ciudad: la lee y comprueba que las piezas encajan entre sí.
    pub fn load(root: &Path) -> Result<Self, String> {
        let city = Self::read(root)?;
        match city.problems().first() {
            Some(p) => Err(p.clone()),
            None => Ok(city),
        }
    }

    /// Lee la carpeta de una ciudad, sin mirar si tiene fallos ([`City::problems`]).
    /// Solo lo dibujado a mano: para el territorio, [`City::whole`].
    pub fn read(root: &Path) -> Result<Self, String> {
        let id = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let file: CityFile = read(&root.join("city.toml"))?.ok_or_else(|| format!("falta {}", root.join("city.toml").display()))?;
        if file.format != CITY_FORMAT {
            return Err(format!("city.toml: es del formato {}, y este juego usa el {CITY_FORMAT}", file.format));
        }
        let mut zones = Vec::new();
        for d in &file.districts {
            let name = format!("d{}_{}.toml", d.at[0], d.at[1]);
            let streets: Option<StreetMap> = read(&root.join("streets").join(&name))?;
            if d.kind == DistrictKind::Free && streets.is_none() {
                return Err(format!("falta streets/{name}: el distrito {:?} es `free` y necesita sus calles", d.at));
            }
            if d.kind == DistrictKind::Grid && streets.is_some() {
                return Err(format!("streets/{name} sobra: el distrito {:?} es `grid` y sus calles las pone el juego", d.at));
            }
            zones.push(Zone {
                coord: DistrictCoord::new(d.at[0], d.at[1]),
                kind: d.kind,
                cars: d.cars,
                open: file
                    .links
                    .iter()
                    .flat_map(|l| [&l.from, &l.to])
                    .filter(|e| e.district == d.at)
                    .filter_map(|e| streets.as_ref()?.node(&e.node))
                    .collect(),
                streets,
                scenery: read(&root.join("scenery").join(&name))?.unwrap_or_default(),
                crowd: read(&root.join("crowd").join(&name))?.unwrap_or_default(),
            });
        }
        let relief = read(&root.join("relief.toml"))?;
        let tunnels = file.underpasses.iter().cloned().map(Tunnel::new).collect();
        let spans = file.bridges.iter().cloned().map(Span::new).collect();
        let networks = networks(&zones, &file.links);
        let rooms = read::<Rooms>(&root.join("rooms.toml"))?.unwrap_or_default().rooms;
        Ok(Self { id, root: root.to_path_buf(), file, zones, relief, territory: None, extent: None, tunnels, spans, rooms, networks })
    }

    /// La ciudad con el resto de su municipio (`territorio/`), si lo tiene: lo que se juega. Los distritos
    /// que ocupan un sitio que ya es de verdad (`without`) se quitan.
    pub fn whole(mut self) -> Result<Self, String> {
        let dir = self.root.join("territorio");
        let Some(mut territory) = Territory::open(&dir)? else { return Ok(self) };
        let extent: Extent = read(&dir.join("municipio.toml"))?.ok_or("falta territorio/municipio.toml")?;
        self.relief = read(&dir.join("relief.toml"))?;
        self.zones.retain(|z| !extent.without.contains(&[z.coord.x, z.coord.z]));
        self.networks = networks(&self.zones, &self.file.links);
        self.file.districts.retain(|d| !extent.without.contains(&d.at));
        (self.file.sea, self.file.car, self.file.skyline, self.file.map) = (extent.sea.clone(), extent.car.clone(), None, None);
        territory.landmarks = extent.landmarks.iter().flat_map(|l| l.references.iter().map(|r| (r.clone(), Landmark { style: l.style, storey: l.storey, least: l.least }))).collect();
        self.tunnels.extend(territory.tunnels.iter().cloned());
        self.territory = Some(Arc::new(territory));
        self.extent = Some(extent);
        match self.problems().into_iter().next() {
            Some(p) => Err(p),
            None => Ok(self),
        }
    }

    /// Casa del decorado en la que cae el punto.
    pub fn room_at(&self, x: f32, z: f32) -> Option<&rooms::Room> {
        self.rooms.iter().find(|r| r.contains(x, z))
    }

    /// Camino a pie de `from` a `to` donde no hay mapa de aceras: recto, salvo que en las casas se entra
    /// por la puerta y se sube por la escalera, a los pasos inferiores se baja por la rampa y los ríos se
    /// cruzan por un puente.
    pub fn way(&self, from: [f32; 3], to: [f32; 3]) -> Vec<[f32; 3]> {
        let mut chain = rooms::way(&self.rooms, from, to);
        if !self.spans.is_empty() {
            let legs: Vec<_> = chain.windows(2).map(|leg| (self.bridges_between(leg[0], leg[1], 3), leg[1])).collect();
            chain = std::iter::once(from).chain(legs.into_iter().flat_map(|(over, end)| over.into_iter().chain([end]))).collect();
        }
        for t in &self.tunnels {
            let mut out = vec![from];
            for leg in chain.windows(2) {
                out.extend(t.detour(leg[0], leg[1]).into_iter().map(|([x, z], below)| [x, if below { self.ground_below(x, z) } else { self.surface(x, z) }, z]));
                out.push(leg[1]);
            }
            chain = out;
        }
        for s in &self.spans {
            let mut out = vec![from];
            for leg in chain.windows(2) {
                out.extend(s.way().detour(leg[0], leg[1]).into_iter().map(|([x, z], up)| [x, s.deck(x, z).filter(|_| up).map_or_else(|| self.soil(x, z), |d| d.floor), z]));
                out.push(leg[1]);
            }
            chain = out;
        }
        chain
    }

    fn hollows(&self) -> impl Iterator<Item = &Hollow> {
        self.zones.iter().flat_map(|z| &z.scenery.hollows)
    }

    /// Los puentes que hay que pasar para ir de `a` a `b` si queda un río por medio. Con más de uno, el
    /// de menos rodeo. `more`: cuántos ríos seguidos se miran.
    fn bridges_between(&self, a: [f32; 3], b: [f32; 3], more: usize) -> Vec<[f32; 3]> {
        let flat = |p: [f32; 3]| [p[0], p[2]];
        let wet = |p: Point, q: Point| self.hollows().any(|h| edges(&h.corners).any(|e| crossing(e, [p, q]).is_some()));
        let (p, q) = (flat(a), flat(b));
        // Quien ya está en un puente sale por él, y quien está en el río no lo tiene por medio.
        let apart = |p: [f32; 3]| self.spans.iter().any(|s| s.holds(p)) || self.hollows().any(|h| within(&h.corners, flat(p)));
        if more == 0 || !wet(p, q) || apart(a) || apart(b) {
            return Vec::new();
        }
        let long = |way: &[[f32; 3]]| way.windows(2).map(|w| far(flat(w[0]), flat(w[1]))).sum::<f32>();
        let ways = self.spans.iter().flat_map(|s| [s.crossing(false), s.crossing(true)]).filter(|w| w.windows(2).any(|l| wet(flat(l[0]), flat(l[1]))));
        let around = |w: &Vec<[f32; 3]>| far(p, flat(w[0])) + long(w) + far(flat(w[w.len() - 1]), q);
        let Some(way) = ways.min_by(|v, w| around(v).total_cmp(&around(w))) else { return Vec::new() };
        let (first, last) = (way[0], way[way.len() - 1]);
        // Los extremos están un paso dentro del tablero: se mira desde la orilla.
        let shore = |inner: [f32; 3], next: [f32; 3]| {
            let k = 1.5 / far(flat(inner), flat(next)).max(1e-3);
            std::array::from_fn(|i| inner[i] + (inner[i] - next[i]) * k)
        };
        let mut out = self.bridges_between(a, shore(first, way[1]), more - 1);
        out.extend_from_slice(&way);
        out.extend(self.bridges_between(shore(last, way[way.len() - 2]), b, more - 1));
        out
    }

    /// Los caminos de los pasos inferiores y de los puentes, cada uno con sus muros.
    fn ways(&self) -> impl Iterator<Item = &Tunnel> {
        self.tunnels.iter().chain(self.spans.iter().map(Span::way))
    }

    /// Un puesto junto a `center`: `spot`, o más cerca si hay por medio el muro de un paso inferior o de un puente.
    pub fn beside(&self, center: [f32; 3], spot: [f32; 3]) -> [f32; 3] {
        let at = |k: f32| std::array::from_fn(|i| center[i] + (spot[i] - center[i]) * k);
        [spot, at(0.75), at(0.5), at(0.25)].into_iter().find(|p| self.ways().all(|t| t.together(center, *p))).unwrap_or(center)
    }

    /// `p`, o el sitio más a mano en el que se cabe si cae en un muro de un paso inferior o de un puente.
    pub fn open_spot(&self, p: [f32; 3]) -> [f32; 3] {
        self.ways().fold(p, |p, t| {
            let [x, z] = t.free([p[0], p[2]], t.holds(p));
            [x, p[1], z]
        })
    }

    /// Dónde acaba alguien a quien empujan de `from` a `to`: los muros de un paso inferior y las barandillas de un puente le
    /// paran.
    pub fn pushed(&self, from: [f32; 3], to: [f32; 3]) -> [f32; 3] {
        if self.ways().any(|t| t.stops(from, to)) { from } else { to }
    }

    /// Trozos sin acera ni terreno, vistos desde arriba: las rampas de los pasos inferiores y las
    /// casas del decorado en las que se entra.
    pub fn holes(&self) -> Vec<[Point; 4]> {
        self.tunnels.iter().flat_map(Tunnel::openings).chain(self.rooms.iter().map(|r| r.corners)).collect()
    }

    /// Altura del suelo sin contar los pasos inferiores ni los puentes de `[[bridge]]`: la de lo que hay más arriba,
    /// también un puente del territorio. Dentro de una casa, la de su planta baja.
    pub fn surface(&self, x: f32, z: f32) -> f32 {
        if let Some(r) = self.room_at(x, z) {
            return r.floors[0];
        }
        match (&self.relief, &self.territory) {
            (Some(r), t) if t.is_none() || r.contains(x, z) => r.height(x, z),
            (_, Some(t)) => t.decks.top(x, z).map_or_else(|| t.height(x, z), |s| s.y),
            _ => 0.0,
        }
    }

    /// Sin cuestas por ningún lado: el suelo está a 0.
    pub fn is_flat(&self) -> bool {
        self.relief.is_none() && self.territory.is_none()
    }

    /// ¿Cae el punto en el territorio, fuera de los distritos dibujados a mano?
    pub fn in_territory(&self, x: f32, z: f32) -> bool {
        self.territory.is_some() && !self.relief.as_ref().is_some_and(|r| r.contains(x, z))
    }

    /// Altura a la que se apoya una casa de `parcels/`: la del suelo delante de su puerta.
    pub fn parcel_base(&self, p: &city_types::ParcelPlacement) -> f32 {
        if let Some(base) = self.territory.as_ref().and_then(|t| t.base_of(p.id())) {
            return base;
        }
        let (c, half) = (p.center_m(), p.size.meters() as f32 / 2.0);
        let (s, k) = p.facing.yaw_degrees().to_radians().sin_cos();
        self.soil(c[0] as f32 - half * s, c[1] as f32 - half * k)
    }

    /// Cajas que paran a la gente y a los coches en una franja de más de [`SOLID_STRIP_M`] de alto (un
    /// pretil, el tablero de un puente): centro, tamaño, giro y cuesta (radianes, a lo largo). En una
    /// ciudad con relieve va a trozos, cada uno con la cuesta de su sitio.
    pub fn strip_boxes(&self, piece: &Piece) -> Vec<([f32; 3], [f32; 3], f32, f32)> {
        let Piece::Strip { from, to, width, y, height, .. } = piece else { return Vec::new() };
        let d = [to[0] - from[0], to[1] - from[1]];
        let long = d[0].hypot(d[1]);
        if *height <= SOLID_STRIP_M || long < 1e-3 {
            return Vec::new();
        }
        let n = self.relief.as_ref().map_or(1.0, |r| (long / r.cell).ceil());
        let at = |t: f32| [from[0] + d[0] * t, from[1] + d[1] * t];
        (0..n as u32)
            .map(|k| {
                let (a, b) = (at(k as f32 / n), at((k + 1) as f32 / n));
                let (ya, yb) = (self.soil(a[0], a[1]), self.soil(b[0], b[1]));
                let center = [(a[0] + b[0]) / 2.0, y + (ya + yb) / 2.0, (a[1] + b[1]) / 2.0];
                (center, [(long / n).hypot(yb - ya), *height, *width], (-d[1]).atan2(d[0]), (yb - ya).atan2(long / n))
            })
            .collect()
    }

    /// Altura de una lámina de agua: la de un río se cuenta desde la cota 0 de la ciudad, como la del mar,
    /// porque no sigue las cuestas; la de una fuente o una piscina, desde el suelo.
    pub fn water_level(&self, corners: &[Point], y: f32, look: WaterLook) -> f32 {
        match (look, corners.first()) {
            (WaterLook::Fountain | WaterLook::Pool, Some([x, z])) => y + self.soil(*x, *z),
            _ => y,
        }
    }

    /// Paso inferior que hay en el punto, al aire o bajo el suelo.
    pub fn dip(&self, x: f32, z: f32) -> Option<Dip> {
        self.tunnels.iter().find_map(|t| t.dip(x, z)).or_else(|| self.under_deck(x, z))
    }

    /// Lo que hay bajo un puente, si se cabe de pie: el suelo u otro puente más bajo.
    fn under_deck(&self, x: f32, z: f32) -> Option<Dip> {
        const STAND_M: f32 = 2.1;
        /// Lo que se aparta de las pilas quien pasa por debajo: van fuera de la calzada.
        const ROOM_M: f32 = 10.0;
        let t = self.territory.as_ref()?;
        let over = t.decks.top(x, z)?;
        let (floor, slope) = t.decks.next(x, over.y, z).map_or_else(|| (t.height(x, z), t.slope(x, z)), |s| (s.y, s.slope));
        let ceiling = over.y - t.decks.thickness;
        (ceiling - floor > STAND_M).then_some(Dip { floor, slope, ceiling: Some(ceiling), room: ROOM_M })
    }

    /// Puente que hay en el punto, visto desde arriba.
    pub fn deck(&self, x: f32, z: f32) -> Option<Deck> {
        self.spans.iter().find_map(|s| s.deck(x, z))
    }

    /// Altura del suelo en el punto: la de las aceras. Siempre 0 en una ciudad llana. En la rampa de un
    /// paso inferior es la de la rampa; donde va cubierto, la de lo que tiene encima. En un puente, la del
    /// tablero.
    pub fn ground(&self, x: f32, z: f32) -> f32 {
        self.deck(x, z).map_or_else(|| self.soil(x, z), |d| d.floor)
    }

    /// Como [`Self::ground`], sin contar los puentes: lo que tienen debajo.
    pub fn soil(&self, x: f32, z: f32) -> f32 {
        match self.dip(x, z) {
            Some(Dip { floor, ceiling: None, .. }) => floor,
            _ => self.surface(x, z),
        }
    }

    /// Como [`Self::soil`], y en un hueco (un río, un foso), la de su fondo.
    pub fn bed(&self, x: f32, z: f32) -> f32 {
        self.hollows().find(|h| within(&h.corners, [x, z])).map_or_else(|| self.soil(x, z), |h| h.floor)
    }

    /// Altura del suelo para quien va por debajo donde se pueda ([`Street::below`]).
    pub fn ground_below(&self, x: f32, z: f32) -> f32 {
        match self.deck(x, z) {
            Some(Deck { floor, underside: None, .. }) => floor,
            _ => self.dip(x, z).map_or_else(|| self.surface(x, z), |d| d.floor),
        }
    }

    /// Altura que separa los dos niveles donde los hay: el techo de un paso inferior, o la cara de abajo de
    /// un puente.
    pub fn split(&self, x: f32, z: f32) -> Option<f32> {
        self.deck(x, z).and_then(|d| d.underside).or_else(|| self.dip(x, z)?.ceiling)
    }

    /// ¿Está a la altura `y` por debajo, dentro de un paso inferior con el techo encima o bajo un puente?
    pub fn is_below(&self, x: f32, y: f32, z: f32) -> bool {
        self.split(x, z).is_some_and(|c| y < c)
    }

    /// ¿Van `a` y `b` por la misma calzada de un paso inferior, aunque uno esté bajo techo y el otro en la rampa?
    pub fn share_tunnel(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        self.tunnels.iter().any(|t| t.holds(a) && t.holds(b))
    }

    /// Altura del suelo que tiene debajo algo que está a la altura `y`.
    pub fn ground_near(&self, x: f32, y: f32, z: f32) -> f32 {
        if let Some(r) = self.room_at(x, z) {
            return r.ground_near(x, y, z);
        }
        if self.is_below(x, y, z) { self.ground_below(x, z) } else { self.ground(x, z) }
    }

    /// Lo que sube el suelo por metro hacia el este y hacia el sur.
    pub fn slope(&self, x: f32, z: f32) -> [f32; 2] {
        self.deck(x, z).map_or_else(|| self.soil_slope(x, z), |d| d.slope)
    }

    fn soil_slope(&self, x: f32, z: f32) -> [f32; 2] {
        if self.room_at(x, z).is_some() {
            return [0.0; 2];
        }
        match self.dip(x, z) {
            Some(Dip { slope, ceiling: None, .. }) => slope,
            _ => match (&self.relief, &self.territory) {
                (Some(r), t) if t.is_none() || r.contains(x, z) => r.slope(x, z),
                (_, Some(t)) => t.decks.top(x, z).map_or_else(|| t.slope(x, z), |s| s.slope),
                _ => [0.0; 2],
            },
        }
    }

    /// Como [`Self::slope`], del suelo que tiene debajo algo que está a la altura `y`.
    pub fn slope_near(&self, x: f32, y: f32, z: f32) -> [f32; 2] {
        if let Some(d) = self.deck(x, z).filter(|d| d.underside.is_none_or(|c| y >= c)) {
            return d.slope;
        }
        match self.dip(x, z) {
            Some(d) if d.ceiling.is_none_or(|c| y < c) => d.slope,
            _ => self.soil_slope(x, z),
        }
    }

    /// Red de tráfico de un distrito: su sitio en [`Self::networks`].
    pub fn network_of(&self, zone: usize) -> usize {
        self.networks.iter().position(|n| n.contains(&zone)).unwrap_or(0)
    }

    /// Paradas con nombre de una red, en el orden en que las lleva su red de carriles.
    pub fn stops_of(&self, network: usize) -> impl Iterator<Item = &BusStopPlace> {
        self.networks[network].iter().filter_map(|z| self.zones[*z].streets.as_ref()).flat_map(|s| &s.bus_stops)
    }

    /// Recorridos de los autobuses de una red: cuántos van y por qué paradas ([`Self::stops_of`]).
    pub fn bus_routes(&self, network: usize) -> Vec<(usize, Vec<usize>)> {
        let names: Vec<Option<&str>> = self.stops_of(network).map(|s| s.name.as_deref()).collect();
        if self.file.bus_lines.is_empty() {
            return if names.is_empty() { Vec::new() } else { vec![(1, (0..names.len()).collect())] };
        }
        self.file
            .bus_lines
            .iter()
            .filter_map(|l| Some((l.buses, l.stops.iter().map(|s| names.iter().position(|n| *n == Some(s))).collect::<Option<Vec<_>>>()?)))
            .collect()
    }

    /// Fallos de los pasos inferiores, los enlaces y las líneas de autobús.
    /// Primer sitio por el que no se cabe al ir de la calle al último piso de una casa del decorado.
    fn tight(&self, room: &rooms::Room) -> Option<String> {
        /// Lo que ocupa una persona, y las alturas a las que se mira: de encima de un escalón a la cabeza.
        const BODY_M: f32 = 0.33;
        const AT_M: [f32; 3] = [0.7, 1.2, 1.7];
        let near = |s: &SolidBox, at: Point| (at[0] + s.center[0] - room.corners[0][0]).hypot(at[1] + s.center[2] - room.corners[0][1]) < 40.0 + s.size[0].max(s.size[2]);
        let models = self.zones.iter().flat_map(Zone::pieces).filter_map(|p| match p {
            Piece::Model { at, y, yaw_deg, scale, absolute, solid, .. } => Some((*at, if *absolute { *y } else { self.ground(at[0], at[1]) + y }, *yaw_deg, *scale, solid)),
            _ => None,
        });
        let walls: Vec<_> = models.flat_map(|(at, y, yaw, scale, solid)| solid.iter().map(move |s| (s, at, y, yaw, scale))).filter(|(s, at, ..)| near(s, *at)).collect();
        let path = room.tour();
        for leg in path.windows(2) {
            let steps = ((leg[1][0] - leg[0][0]).hypot(leg[1][2] - leg[0][2]) / 0.1).ceil().max(1.0) as i32;
            for k in 0..=steps {
                let t = k as f32 / steps as f32;
                let p = [0, 1, 2].map(|i| leg[0][i] + (leg[1][i] - leg[0][i]) * t);
                let hit = AT_M.iter().any(|h| walls.iter().any(|(s, at, y, yaw, scale)| s.distance(*at, *y, *yaw, *scale, [p[0], p[1] + h, p[2]]) < BODY_M));
                if hit {
                    return Some(format!("rooms.toml: en la casa «{}» no se cabe en ({:.2}, {:.2}), a {:.2} de altura", room.name, p[0], p[2], p[1]));
                }
            }
        }
        None
    }

    fn joints(&self) -> Vec<String> {
        let mut out = Vec::new();
        out.extend(self.rooms.iter().flat_map(rooms::Room::problems));
        if out.is_empty() {
            out.extend(self.rooms.iter().filter_map(|r| self.tight(r)));
        }
        if self.relief.is_none() && !self.rooms.is_empty() {
            out.push("rooms.toml: las casas con interior necesitan `relief.toml`, aunque sea llano".into());
        }
        for t in &self.tunnels {
            let who = &t.plan.name;
            if self.relief.is_none() && self.territory.is_none() {
                out.push(format!("city.toml: el paso inferior «{who}» necesita `relief.toml`, aunque sea llano"));
                continue;
            }
            out.extend(t.problems(|x, z| self.surface(x, z)).into_iter().map(|p| format!("city.toml: el paso inferior «{who}»: {p}")));
        }
        for (i, s) in self.spans.iter().enumerate() {
            let who = &s.plan.name;
            out.extend(s.problems(|x, z| self.soil(x, z), |x, z| self.bed(x, z)).into_iter().map(|p| format!("city.toml: el puente «{who}»: {p}")));
            // Dos alturas en un punto, y no tres.
            if let Some(o) = self.spans[..i].iter().find(|o| s.overlaps(o) || o.overlaps(s)) {
                out.push(format!("city.toml: el puente «{who}» se cruza con «{}»: en cada sitio caben dos alturas", o.plan.name));
            }
            if s.sections().flat_map(|k| s.samples(k, s.plan.half_width)).any(|(p, _)| self.dip(p[0], p[1]).is_some() || self.room_at(p[0], p[1]).is_some()) {
                out.push(format!("city.toml: el puente «{who}» pisa un paso inferior o una casa de `rooms.toml`: en cada sitio caben dos alturas"));
            }
        }
        for l in &self.file.links {
            let end = |e: &LinkEnd| -> Result<(Point, &Street), String> {
                let at = format!("[{}, {}]", e.district[0], e.district[1]);
                let map = self.zones.iter().find(|z| [z.coord.x, z.coord.z] == e.district).and_then(|z| z.streets.as_ref()).ok_or(format!("el distrito {at} no tiene calles a mano"))?;
                let node = map.node(&e.node).ok_or(format!("el distrito {at} no tiene el nudo «{}»", e.node))?;
                let mut through = map.streets.iter().filter(|s| s.through.contains(&e.node));
                match (through.next(), through.next()) {
                    (Some(s), None) if s.through.first() == Some(&e.node) || s.through.last() == Some(&e.node) => Ok((map.nodes[node].at, s)),
                    _ => Err(format!("en «{}» de {at} no acaba una calle, y solo una", e.node)),
                }
            };
            match (end(&l.from), end(&l.to)) {
                (Ok((a, s)), Ok((b, t))) => {
                    // Lo que llega por cada lado tiene que salir por el otro. En su último nudo acaba el sentido de `through`.
                    let ends = |s: &Street, node: &String| s.through.last() == Some(node);
                    let (s_last, t_last) = (ends(s, &l.from.node), ends(t, &l.to.node));
                    if s.lanes_of(!s_last) != t.lanes_of(t_last) || s.lanes_of(s_last) != t.lanes_of(!t_last) {
                        let clash = s.one_way && t.one_way && s_last == t_last;
                        out.push(if clash {
                            format!("city.toml: «{}» y «{}» se unen (`link`), pero sus sentidos van uno contra otro", s.name, t.name)
                        } else {
                            format!("city.toml: «{}» y «{}» se unen (`link`) con distintos carriles", s.name, t.name)
                        });
                    }
                    let gap = (a[0] - b[0]).hypot(a[1] - b[1]);
                    if gap > 40.0 {
                        out.push(format!("city.toml: «{}» y «{}» se unen (`link`) a {gap:.0} m una de otra; como mucho, 40", s.name, t.name));
                    }
                }
                (a, b) => out.extend([a.err(), b.err()].into_iter().flatten().map(|e| format!("city.toml: un `link` no encaja: {e}"))),
            }
        }
        for l in &self.file.bus_lines {
            if l.buses == 0 || l.stops.len() < 2 {
                out.push(format!("city.toml: la línea «{}» necesita algún autobús y dos paradas o más", l.name));
            }
            let has = |n: usize, s: &String| self.stops_of(n).any(|p| p.name.as_ref() == Some(s));
            if !(0..self.networks.len()).any(|n| l.stops.iter().all(|s| has(n, s))) {
                out.push(format!("city.toml: la línea «{}» pasa por paradas que no existen o que no están unidas por calles", l.name));
            }
        }
        out
    }

    /// Fallos que impiden abrir la ciudad, con el fichero donde están.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let f = &self.file;
        if f.name.trim().is_empty() {
            out.push("city.toml: falta el nombre (`name`)".into());
        }
        if self.zones.is_empty() {
            out.push("city.toml: hace falta al menos un [[district]]".into());
        }
        for (i, z) in self.zones.iter().enumerate() {
            if self.zones[..i].iter().any(|o| o.coord == z.coord) {
                out.push(format!("city.toml: el distrito [{}, {}] está repetido", z.coord.x, z.coord.z));
            }
        }
        // El juego lleva un solo mapa de aceras para los peatones que entran en las casas.
        if self.zones.iter().filter(|z| !z.is_free()).count() > 1 {
            out.push("city.toml: de momento solo puede haber un distrito `grid`; los demás, `free`".into());
        }
        if let Some(r) = &self.relief {
            out.extend(r.problems().into_iter().map(|p| format!("relief.toml: {p}")));
        }
        let mut inside = |what: &str, p: Point| {
            if self.zone_at(p).is_none() {
                out.push(format!("city.toml: {what} está en ({}, {}), fuera de todos los distritos", p[0], p[1]));
            }
        };
        inside("el comienzo (`start`)", f.start.at);
        f.car.iter().for_each(|c| inside("el coche (`car`)", c.at));
        f.shops.garage.iter().for_each(|p| inside("el taller (`shops.garage`)", *p));
        f.shops.guns.iter().for_each(|p| inside("la armería (`shops.guns`)", *p));
        f.stores.iter().for_each(|s| inside(&format!("el puesto «{}» (`store`)", s.name), s.at));
        f.jobs.delivery.iter().for_each(|p| inside("el encargo de reparto (`jobs.delivery`)", *p));
        f.jobs.survive.iter().for_each(|p| inside("el encargo de aguantar (`jobs.survive`)", *p));
        if let Some(r) = &f.jobs.race {
            inside("la contrarreloj (`jobs.race`)", r.at);
            if r.lap.is_empty() {
                out.push("city.toml: la contrarreloj no tiene aros (`lap`)".into());
            } else if let (Some(z), true) = (self.zone_at(r.at), r.lap.iter().any(|p| self.zone_at(*p).map(|z| self.network_of(z)) != self.zone_at(r.at).map(|z| self.network_of(z)))) {
                out.push(format!("city.toml: los aros de la contrarreloj tienen que estar en la misma red de calles que su salida (distrito [{}, {}])", self.zones[z].coord.x, self.zones[z].coord.z));
            }
        }
        for s in f.stores.iter().filter(|s| s.at == s.towards) {
            out.push(format!("city.toml: el puesto «{}» no mira a ningún lado (`towards` es igual que `at`)", s.name));
        }
        for d in f.doors.iter().filter(|d| d.name.trim().is_empty()) {
            out.push(format!("city.toml: la puerta de ({}, {}) no tiene nombre", d.outside.at[0], d.outside.at[2]));
        }
        if f.train.as_ref().is_some_and(|t| t.stops.is_empty() || t.from == t.to) {
            out.push("city.toml: el tren necesita una vía con largo y al menos una parada".into());
        }
        if f.sea.as_ref().is_some_and(|s| s.level >= 0.0) {
            out.push("city.toml: el mar (`sea.level`) va por debajo de las calles, que están a 0".into());
        }
        for h in f.furnished.iter().filter(|h| h.room == Room::KitchenAndBath && h.rect.is_none()) {
            out.push(format!("city.toml: la cocina con baño de «{}» necesita su hueco (`rect`)", h.parcel));
        }
        for z in &self.zones {
            let name = format!("d{}_{}.toml", z.coord.x, z.coord.z);
            if z.is_quiet() && z.cars > 0 {
                out.push(format!("city.toml: el distrito [{}, {}] lleva coches (`cars`) y no tiene calles", z.coord.x, z.coord.z));
            }
            if let Some(s) = &z.streets {
                out.extend(s.problems().into_iter().map(|p| format!("streets/{name}: {p}")));
            }
            out.extend(z.crowd.problems().into_iter().map(|p| format!("crowd/{name}: {p}")));
            for h in &z.scenery.hollows {
                if h.corners.len() < 3 || h.floor >= -0.2 {
                    out.push(format!("scenery/{name}: un [[hollow]] necesita al menos tres esquinas y un fondo (`floor`) por debajo de -0.2"));
                }
            }
            for p in z.pieces() {
                match p {
                    Piece::Water { corners, .. } if corners.len() < 3 => out.push(format!("scenery/{name}: un `water` necesita al menos tres esquinas")),
                    Piece::Light { lumens, range, .. } if *lumens <= 0.0 || *range <= 0.0 => out.push(format!("scenery/{name}: un `light` necesita `lumens` y `range` mayores que cero")),
                    Piece::Flag { stripes, .. } if (stripes.iter().map(|s| s.1).sum::<f32>() - 1.0).abs() > 0.01 => out.push(format!("scenery/{name}: las franjas de una `flag` tienen que sumar 1")),
                    _ => {}
                }
            }
        }
        if out.is_empty() {
            out.extend(self.joints());
        }
        out
    }

    /// Distrito en el que cae un punto.
    pub fn zone_at(&self, p: Point) -> Option<usize> {
        self.zones.iter().position(|z| {
            let [x0, z0, x1, z1] = z.rect();
            p[0] >= x0 && p[0] < x1 && p[1] >= z0 && p[1] < z1
        })
    }

    /// Llanura de alrededor: `reach` metros a cada lado del origen o, si la ciudad no cabe, a cada lado
    /// de ella.
    pub fn plain(&self, reach: f32) -> Rect {
        const MARGIN_M: f32 = 500.0;
        let all = self.zones.iter().map(Zone::rect).chain(self.relief.as_ref().map(|r| r.rect()));
        let Some([x0, z0, x1, z1]) = all.reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]) else { return [-reach, -reach, reach, reach] };
        if x0.min(z0) - MARGIN_M >= -reach && x1.max(z1) + MARGIN_M <= reach {
            return [-reach, -reach, reach, reach];
        }
        [x0 - reach, z0 - reach, x1 + reach, z1 + reach]
    }

    /// Distrito en el que cae un punto o, si está fuera de todos, el más cercano.
    pub fn nearest_zone(&self, p: Point) -> usize {
        self.zone_at(p).unwrap_or_else(|| (0..self.zones.len()).min_by(|a, b| self.zones[*a].gap(p).total_cmp(&self.zones[*b].gap(p))).unwrap_or(0))
    }

    /// ¿Se anda por aquí en línea recta? En los distritos `free` no hay mapa de aceras.
    pub fn is_free_at(&self, x: f32, z: f32) -> bool {
        if self.in_territory(x, z) {
            return true;
        }
        self.zones.get(self.nearest_zone([x, z])).is_some_and(Zone::is_free)
    }

    /// El distrito en cuadrícula, si lo hay.
    pub fn grid(&self) -> Option<&Zone> {
        self.zones.iter().find(|z| !z.is_free())
    }
}

impl Zone {
    /// Metros desde `p` hasta el distrito; 0 dentro.
    pub fn gap(&self, p: Point) -> f32 {
        let [x0, z0, x1, z1] = self.rect();
        let (dx, dz) = ((x0 - p[0]).max(p[0] - x1).max(0.0), (z0 - p[1]).max(p[1] - z1).max(0.0));
        (dx * dx + dz * dz).sqrt()
    }
}

impl Street {
    /// Lo que tiene que haber entre los ejes de dos carriles vecinos (m).
    const LANE_GAP_M: f32 = 2.6;

    /// Carriles de un sentido (`back`: el contrario al de `through`), del de dentro al de fuera.
    pub fn lanes_of(&self, back: bool) -> &[f32] {
        match back {
            true if self.one_way => &[],
            true if !self.lanes_back.is_empty() => &self.lanes_back,
            _ => &self.lanes,
        }
    }

    /// De dos sentidos con los mismos carriles en los dos.
    pub fn is_even(&self) -> bool {
        !self.one_way && self.lanes_back.is_empty()
    }

    /// Fallos de los carriles.
    fn lane_problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let unordered = |lanes: &[f32]| lanes.windows(2).any(|w| w[1] <= w[0]);
        if self.is_even() {
            if self.lanes.is_empty() || self.lanes.iter().any(|l| *l <= 0.0) || unordered(&self.lanes) {
                out.push("`lanes` va del carril de dentro al de fuera, en metros desde el centro".into());
            }
        } else {
            let tight = |lanes: &[f32]| lanes.windows(2).any(|w| w[1] - w[0] < Self::LANE_GAP_M);
            if self.lanes.is_empty() || tight(&self.lanes) || tight(&self.lanes_back) {
                out.push(format!("los carriles de un mismo sentido van de izquierda a derecha, a {} m o más uno de otro", Self::LANE_GAP_M));
            }
            if self.one_way && !self.lanes_back.is_empty() {
                out.push("es de un sentido (`one_way`): no lleva `lanes_back`".into());
            } else if let ([a, ..], [b, ..]) = (&self.lanes[..], &self.lanes_back[..])
                && a + b < Self::LANE_GAP_M
            {
                out.push(format!("los dos sentidos se pisan: el primer número de `lanes` y el de `lanes_back` suman {:.1}, y hacen falta {}", a + b, Self::LANE_GAP_M));
            }
        }
        if !self.room.is_empty() && self.room.len() != self.lanes.len() {
            out.push("`room` lleva un par por carril".into());
        }
        if !self.room_back.is_empty() && self.room_back.len() != self.lanes_back.len() {
            out.push("`room_back` lleva un par por carril de `lanes_back`".into());
        }
        out
    }
}

impl StreetMap {
    pub fn node(&self, id: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.id == id)
    }

    pub fn street(&self, name: &str) -> Option<usize> {
        self.streets.iter().position(|s| s.name == name)
    }

    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (i, n) in self.nodes.iter().enumerate() {
            if self.node(&n.id) != Some(i) {
                out.push(format!("hay dos nudos con el nombre «{}»", n.id));
            }
            if n.roundabout.is_some_and(|r| !(10.0..60.0).contains(&r)) || (n.roundabout.is_some() && n.lights) {
                out.push(format!("la glorieta «{}» va sin semáforo y con un radio de 10 a 60 m", n.id));
            }
            if let Some(ring) = &n.arm_of
                && !self.nodes.iter().any(|o| o.id == *ring && o.roundabout.is_some())
            {
                out.push(format!("el nudo «{}» entra en «{ring}» (`arm_of`), que no es una glorieta", n.id));
            }
        }
        if self.streets.is_empty() && !self.nodes.is_empty() {
            out.push("hay nudos y ninguna [[street]]; en un distrito sin tráfico, las dos listas van vacías".into());
        }
        for (i, s) in self.streets.iter().enumerate() {
            let who = format!("la calle «{}»", s.name);
            if self.street(&s.name) != Some(i) {
                out.push(format!("{who} está repetida"));
            }
            if s.through.len() < 2 {
                out.push(format!("{who} necesita al menos dos nudos en `through`"));
            }
            for id in s.through.iter().filter(|id| self.node(id).is_none()) {
                out.push(format!("{who} pasa por el nudo «{id}», que no existe"));
            }
            if s.stop_before.len() != s.through.len() {
                out.push(format!("{who}: `stop_before` lleva un número por nudo ({} y {})", s.stop_before.len(), s.through.len()));
            }
            out.extend(s.lane_problems().into_iter().map(|p| format!("{who}: {p}")));
            if s.speed <= 0.0 {
                out.push(format!("{who}: la velocidad tiene que ser mayor que cero"));
            }
            for (w, t) in s.through.windows(2).zip(s.stop_before.windows(2)) {
                if let (Some(a), Some(b)) = (self.node(&w[0]), self.node(&w[1])) {
                    let (a, b) = (self.nodes[a].at, self.nodes[b].at);
                    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
                    if len - t[0] - t[1] < 8.0 {
                        out.push(format!("{who}: entre «{}» y «{}» solo quedan {:.0} m de carril; hacen falta 8", w[0], w[1], len - t[0] - t[1]));
                    }
                }
            }
        }
        for b in &self.bus_stops {
            match self.street(&b.street) {
                None => out.push(format!("hay una parada de bus en la calle «{}», que no existe", b.street)),
                Some(i) if b.section + 1 >= self.streets[i].through.len() => out.push(format!("la calle «{}» no tiene tramo {}", b.street, b.section)),
                Some(i) if b.backwards && self.streets[i].one_way => out.push(format!("hay una parada de bus en sentido contrario (`backwards`) en la calle «{}», que es de un sentido", b.street)),
                _ => {}
            }
        }
        if self.ground.iter().any(|g| g.len() < 3) {
            out.push("cada contorno de la calzada (`ground`) necesita al menos tres esquinas".into());
        }
        for b in self.blocks.iter().filter(|b| b.corners.len() < 3) {
            out.push(format!("la manzana «{}» necesita al menos tres esquinas", b.name));
        }
        if let Some(a) = &self.avenue {
            match self.street(&a.street) {
                None => out.push(format!("la avenida va por la calle «{}», que no existe", a.street)),
                Some(i) if !self.streets[i].is_even() => out.push(format!("la avenida va por la calle «{}», que no lleva los mismos carriles en los dos sentidos", a.street)),
                _ => {}
            }
            if a.axis.len() < 2 || a.axis.windows(2).any(|w| w[1][0] <= w[0][0]) {
                out.push("el eje de la avenida (`axis`) va de oeste a este, con dos puntos o más".into());
            }
        }
        out
    }
}

impl Crowd {
    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        for r in &self.routes {
            match (&r.ring, r.points.len()) {
                (Some(_), 0) => {}
                (Some(_), _) => out.push(format!("el paseo «{}» tiene puntos y óvalo: deja solo uno", r.name)),
                (None, n) if n < 2 => out.push(format!("el paseo «{}» necesita al menos dos puntos", r.name)),
                (None, n) => {
                    for p in r.pauses.iter().filter(|p| p.point >= n) {
                        out.push(format!("el paseo «{}» para en el punto {}, y solo llega al {}", r.name, p.point, n - 1));
                    }
                }
            }
        }
        out
    }
}

/// Lee un TOML; `None` si el fichero no está.
fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let name = path.components().rev().take(2).collect::<Vec<_>>();
    let name: PathBuf = name.into_iter().rev().collect();
    toml::from_str(&text).map(Some).map_err(|e| format!("{}: {e}", name.display()))
}

// ------------------------------------------------------- la que está en marcha

/// Carpeta con todas las ciudades.
pub fn cities_dir() -> PathBuf {
    std::env::var_os("OC_CIUDADES").map_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades")), PathBuf::from)
}

/// Ciudades instaladas (carpetas con `city.toml`), por nombre de carpeta.
pub fn installed() -> Vec<String> {
    let Ok(dirs) = std::fs::read_dir(cities_dir()) else { return Vec::new() };
    let mut out: Vec<String> = dirs.flatten().filter(|d| d.path().join("city.toml").is_file()).map(|d| d.file_name().to_string_lossy().into_owned()).collect();
    out.sort();
    out
}

static CURRENT: OnceLock<City> = OnceLock::new();

/// Abre la primera de `wanted` que funcione; si ninguna, la de siempre. Devuelve los avisos de las
/// que no se han podido abrir. Solo cuenta la primera llamada.
///
/// `whole`: con el resto de su municipio ([`City::whole`]).
pub fn open(wanted: &[String], whole: bool) -> Vec<String> {
    let mut notes = Vec::new();
    CURRENT.get_or_init(|| {
        for id in wanted.iter().map(String::as_str).chain([PREFERRED, FALLBACK]) {
            let root = cities_dir().join(id);
            if !root.join("city.toml").is_file() {
                continue;
            }
            match City::load(&root).and_then(|c| if whole { c.whole() } else { Ok(c) }) {
                Ok(c) => return c,
                Err(e) => notes.push(format!("no se puede abrir la ciudad «{id}»: {e}")),
            }
        }
        panic!("no hay ninguna ciudad que abrir en {}: {}", cities_dir().display(), notes.join("; "));
    });
    notes
}

/// Pone en marcha la ciudad de una carpeta cualquiera, para las pruebas. Solo cuenta la primera.
pub fn open_at(root: &Path) -> Result<(), String> {
    let city = City::load(root)?;
    CURRENT.get_or_init(|| city);
    Ok(())
}

/// La ciudad en marcha. Si nadie ha abierto ninguna, `OC_CIUDAD` o la de siempre, solo con lo dibujado
/// a mano.
pub fn current() -> &'static City {
    if CURRENT.get().is_none() {
        open(&std::env::var("OC_CIUDAD").into_iter().collect::<Vec<_>>(), false);
    }
    CURRENT.get().expect("ciudad abierta")
}

/// Altura del suelo de la ciudad en marcha.
pub fn ground(x: f32, z: f32) -> f32 {
    current().ground(x, z)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sin decir nada no se pide ninguno, y los refuerzos solo llegan con la cosa seria.
    #[test]
    fn backup_wears_its_uniform_only_when_it_gets_serious() {
        let ask = |text: &str| toml::from_str::<Police>(text).unwrap();
        assert_eq!(ask("").uniform(5), None);
        let same = ask("patrol = 'verde'");
        assert_eq!((same.uniform(0), same.uniform(5)), (Some("verde"), Some("verde")));
        let both = ask("patrol = 'verde'\nbackup = 'negro'");
        assert_eq!((both.uniform(BACKUP_LEVEL - 1), both.uniform(BACKUP_LEVEL)), (Some("verde"), Some("negro")));
        assert_eq!(ask("backup = 'negro'").uniform(1), None);
    }

    /// Un pretil para y una raya pintada no; en una cuesta, los trozos empalman y van con ella.
    #[test]
    fn tall_strips_are_solid_and_follow_the_slope() {
        let strip = |height| Piece::Strip { from: [2.0, 4.0], to: [2.0, 14.0], width: 0.4, y: height / 2.0, height, finish: Finish::Sandstone };
        let mut city = City::read(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo"))).unwrap();
        assert!(city.strip_boxes(&strip(0.03)).is_empty());
        let flat = city.strip_boxes(&strip(1.0));
        assert_eq!((flat.len(), flat[0].0, flat[0].1, flat[0].3), (1, [2.0, 0.5, 9.0], [10.0, 1.0, 0.4], 0.0));
        city.relief = Some(Relief { at: [0.0, 0.0], cell: 2.0, heights: (0..10).map(|i| vec![i as f32 * 0.1; 10]).collect() });
        let hill = city.strip_boxes(&strip(1.0));
        assert_eq!(hill.len(), 5);
        for (k, (c, size, _, pitch)) in hill.iter().enumerate() {
            assert!((c[1] - (0.5 + 0.05 * c[2])).abs() < 1e-5 && (c[2] - (5.0 + 2.0 * k as f32)).abs() < 1e-5, "{c:?}");
            assert!((pitch.tan() - 0.05).abs() < 1e-5 && (size[0] * pitch.cos() - 2.0).abs() < 1e-5);
        }
    }

    /// Sin relieve, el suelo está a 0 justo; con él, a lo que diga.
    #[test]
    fn a_city_without_relief_is_flat() {
        let mut city = City::load(&cities_dir().join(FALLBACK)).unwrap();
        assert!(city.relief.is_none(), "la de ejemplo es llana");
        for (x, z) in [(0.0, 0.0), (350.0, 222.0), (-900.0, 4000.0)] {
            assert_eq!((city.ground(x, z), city.slope(x, z)), (0.0, [0.0; 2]));
        }
        city.relief = Some(Relief { at: [0.0, 0.0], cell: 512.0, heights: vec![vec![0.0, 51.2]; 2] });
        assert!((city.ground(256.0, 100.0) - 25.6).abs() < 1e-3);
    }

    /// Dentro de una casa del decorado se pisa su suelo, aunque la calle esté en cuesta.
    #[test]
    fn a_room_has_its_own_floors() {
        let mut city = City::load(&cities_dir().join(FALLBACK)).unwrap();
        city.relief = Some(Relief { at: [-50.0, -50.0], cell: 200.0, heights: vec![vec![0.0, 20.0]; 2] });
        city.rooms = vec![crate::rooms::tests::house()];
        assert_eq!((city.ground(5.0, 4.0), city.ground_near(5.0, 5.9, 4.0), city.slope(5.0, 4.0)), (1.0, 5.0, [0.0; 2]));
        assert!((city.ground(5.0, -4.0) - 5.5).abs() < 1e-3 && city.slope(5.0, -4.0)[0] > 0.04);
        assert_eq!(city.holes(), vec![city.rooms[0].corners]);
    }

    /// La distancia a una caja inclinada: por encima de la rampa, en perpendicular a ella.
    #[test]
    fn boxes_can_be_ramps() {
        let ramp = SolidBox { center: [0.0, 0.0, 0.0], size: [10.0, 0.2, 1.0], yaw_deg: 90.0, tilt_deg: 30.0 };
        // Girada 90°, su +x mira a −z: sube hacia el norte.
        let up = |z: f32, over: f32| [0.0, -z * 30f32.to_radians().tan() + over, z];
        for z in [-3.0, 0.0, 3.0] {
            let d = ramp.distance([0.0; 2], 0.0, 0.0, 1.0, up(z, 1.0));
            assert!((d - (30f32.to_radians().cos() - 0.1)).abs() < 1e-3, "{z}: {d}");
        }
        assert_eq!(ramp.distance([0.0; 2], 0.0, 0.0, 1.0, up(2.0, 0.0)), 0.0);
    }

    /// En un paso inferior hay dos suelos: manda el que se tiene debajo.
    #[test]
    fn an_underpass_has_two_grounds() {
        let mut city = City::load(&cities_dir().join(FALLBACK)).unwrap();
        city.relief = Some(Relief { at: [-50.0, -50.0], cell: 400.0, heights: vec![vec![0.0; 2]; 2] });
        city.tunnels = vec![Tunnel::new(crate::underpass::tests::bent())];
        assert_eq!(city.joints(), Vec::<String>::new());
        // La rampa está al aire: solo hay un suelo.
        assert!((city.ground(15.0, 0.0) + 1.5).abs() < 1e-4 && (city.ground_near(15.0, 3.0, 0.0) + 1.5).abs() < 1e-4);
        // Donde va cubierto, dos.
        assert_eq!((city.ground(80.0, 25.0), city.ground_below(80.0, 25.0)), (0.0, -6.0));
        assert_eq!((city.ground_near(80.0, 0.9, 25.0), city.ground_near(80.0, -5.1, 25.0)), (0.0, -6.0));
        assert!(city.is_below(80.0, -5.1, 25.0) && !city.is_below(80.0, 0.9, 25.0) && !city.is_below(15.0, -1.0, 0.0));
        assert_eq!(city.ground_below(200.0, 200.0), 0.0);
        // De la calle de encima a la calzada se baja por la rampa, y cada paso va a la altura de su suelo.
        let (top, road) = ([80.0, 0.0, 25.0], [80.0, -6.0, 25.0]);
        let way = city.way(top, road);
        assert!(way.len() > 3 && way[0] == top && way[way.len() - 1] == road);
        assert!(way.iter().all(|p| (city.ground_near(p[0], p[1], p[2]) - p[1]).abs() < 1e-3), "{way:?}");
        // Nadie se pone al otro lado de un muro: ni fuera del túnel ni en la calle de encima.
        assert_eq!(city.beside(top, [83.0, 0.0, 25.0]), [83.0, 0.0, 25.0]);
        assert_eq!(city.open_spot(top), top);
        let off = city.open_spot([15.0, 0.0, 6.2])[2];
        assert!(off > 6.4, "en el pretil no se está: {off}");
        let slot = city.beside(road, [92.0, -6.0, 25.0]);
        assert!(slot[0] > 80.0 && slot[0] < 86.0, "{slot:?}");
        city.relief = None;
        assert!(city.joints()[0].contains("necesita `relief.toml`"));
    }

    /// Un puente sobre un río en una ciudad llana: por encima se pisa el tablero, por debajo sigue lo que
    /// había, y a pie se cruza por él aunque quede a un lado.
    #[test]
    fn a_bridge_has_two_grounds_and_is_the_way_over_the_river() {
        let mut city = City::load(&cities_dir().join(FALLBACK)).unwrap();
        city.zones[0].scenery.hollows = vec![Hollow { corners: vec![[45.0, -300.0], [75.0, -300.0], [75.0, 300.0], [45.0, 300.0]], floor: -4.0, wall: Finish::Stone }];
        city.spans = vec![Span::new(crate::bridge::tests::hump())];
        assert_eq!(city.joints(), Vec::<String>::new());
        assert_eq!((city.ground(60.0, 0.0), city.ground_below(60.0, 0.0), city.soil(60.0, 0.0), city.bed(60.0, 0.0)), (6.0, 0.0, 0.0, -4.0));
        assert!((city.ground(20.0, 0.0) - 3.0).abs() < 1e-4 && (city.ground_below(20.0, 0.0) - 3.0).abs() < 1e-4, "la rampa es maciza");
        assert_eq!((city.ground_near(60.0, 6.9, 0.0), city.ground_near(60.0, 0.9, 0.0)), (6.0, 0.0));
        assert!(city.is_below(60.0, 0.9, 0.0) && !city.is_below(60.0, 6.0, 0.0) && !city.is_below(20.0, 0.9, 0.0));
        assert_eq!((city.slope_near(20.0, 3.0, 0.0)[0] > 0.1, city.slope_near(60.0, 0.0, 0.0)), (true, [0.0; 2]));
        // De orilla a orilla, lejos del puente.
        for (from, to) in [([30.0, 0.0, 80.0], [100.0, 0.0, 90.0]), ([100.0, 0.0, 90.0], [30.0, 0.0, 80.0])] {
            let way = city.way(from, to);
            assert!(way.iter().any(|p| p[1] > 5.9) && way[0] == from && way[way.len() - 1] == to, "{way:?}");
            for w in way.windows(2) {
                for k in 0..=40 {
                    let p: [f32; 3] = std::array::from_fn(|i| w[0][i] + (w[1][i] - w[0][i]) * k as f32 / 40.0);
                    assert!(!(45.0..75.0).contains(&p[0]) || p[1] > 4.0, "se cae al río en {p:?}: {way:?}");
                }
            }
        }
        assert_eq!(city.way([30.0, 0.0, 80.0], [20.0, 0.0, -90.0]).len(), 4, "en la misma orilla solo se rodea la rampa");
        assert_eq!(city.pushed([60.0, 6.0, 5.0], [60.0, 6.0, 6.5]), [60.0, 6.0, 5.0], "la barandilla para");
        city.spans.push(Span::new(Bridge { axis: vec![[60.0, -60.0, 0.0], [60.0, 60.0, 0.0]], ..crate::bridge::tests::plain() }));
        assert!(city.joints().iter().any(|p| p.contains("se cruza con")));
    }

    /// La rampa y lo cubierto son la misma calzada; la calle de encima, otra.
    #[test]
    fn the_ramp_and_the_covered_part_are_one_road() {
        let mut city = City::load(&cities_dir().join(FALLBACK)).unwrap();
        city.tunnels = vec![Tunnel::new(crate::underpass::tests::bent())];
        let (roofed, ramp, street) = ([80.0, -5.2, 25.0], [40.0, -3.2, 2.0], [80.0, 0.9, 25.0]);
        assert!(city.is_below(80.0, -5.2, 25.0) && !city.is_below(40.0, -3.2, 2.0));
        assert!(city.share_tunnel(roofed, ramp) && !city.share_tunnel(roofed, street) && !city.share_tunnel(ramp, street));
    }

    /// Los enlaces juntan distritos en una red; sin ellos, cada uno va por su cuenta.
    #[test]
    fn links_join_districts() {
        let city = City::load(&cities_dir().join(FALLBACK)).unwrap();
        assert_eq!(city.networks, vec![vec![0], vec![1]]);
        let end = |x, node: &str| LinkEnd { district: [x, 0], node: node.into() };
        let link = |a, b| Link { from: end(a, "x"), to: end(b, "y") };
        let zones: Vec<Zone> = (0..4).map(|x| Zone { coord: DistrictCoord::new(x, 0), ..city.zones[1].clone() }).collect();
        assert_eq!(networks(&zones, &[link(2, 3), link(3, 0)]), vec![vec![0, 2, 3], vec![1]]);
        // Uno sin calles va con el más cercano que las tenga, y no puede llevar coches.
        let mut quiet = zones.clone();
        quiet[0].streets = Some(toml::from_str("node = []\nstreet = []\nblock = []").unwrap());
        assert_eq!(networks(&quiet, &[link(2, 3)]), vec![vec![0, 1], vec![2, 3]]);
        // Ninguno las tiene: solo hay las del municipio.
        for z in &mut quiet {
            z.streets = Some(StreetMap::default());
        }
        assert_eq!(networks(&quiet, &[]), vec![vec![0, 1, 2, 3]]);
        let mut empty = city.clone();
        empty.zones[1].streets.clone_from(&quiet[0].streets);
        assert!(empty.problems()[0].contains("lleva coches"));
        empty.zones[1].cars = 0;
        assert_eq!(empty.problems(), Vec::<String>::new());
        let mut bad = city.clone();
        bad.file.links = vec![link(0, 1)];
        let p = bad.problems().join("\n");
        assert!(p.contains("[0, 0] no tiene calles a mano") && p.contains("no tiene el nudo «y»"), "{p}");
        bad.file.links.clear();
        bad.file.bus_lines = vec![BusLine { name: "1".into(), buses: 1, stops: vec!["a".into(), "b".into()] }];
        assert!(bad.problems()[0].contains("paradas que no existen"));
    }

    fn streets(text: &str) -> Vec<String> {
        toml::from_str::<StreetMap>(text).unwrap().problems()
    }

    const TWO: &str = r#"
        [[node]]
        id = "a"
        at = [10.0, 10.0]
        [[node]]
        id = "b"
        at = [90.0, 10.0]
        [[block]]
        name = "norte"
        corners = [[0.0, 0.0, 0.0, 0.0], [9.0, 0.0, 0.0, 0.0], [9.0, 5.0, 0.0, 0.0]]
    "#;

    /// Una pared girada tapa lo que tapa en la calle, también si el modelo gira y crece.
    #[test]
    fn a_turned_wall_covers_its_own_ground() {
        let wall = SolidBox { center: [10.0, 1.0, 0.0], size: [8.0, 2.0, 0.5], yaw_deg: 90.0, tilt_deg: 0.0 };
        let covers = |yaw, scale, p| wall.covers([100.0, 50.0], yaw, scale, p);
        assert!(covers(0.0, 1.0, [110.0, 53.5]) && !covers(0.0, 1.0, [113.5, 50.0]), "va de norte a sur");
        assert!(covers(90.0, 1.0, [103.5, 40.0]) && !covers(90.0, 1.0, [100.0, 43.5]), "con el modelo girado, de oeste a este");
        assert!(covers(0.0, 2.0, [120.0, 57.5]) && !covers(0.0, 2.0, [110.0, 50.0]));
    }

    #[test]
    fn mistakes_in_the_streets_are_explained() {
        let good = format!("{TWO}\n[[street]]\nname = \"Mayor\"\nthrough = [\"a\", \"b\"]\nstop_before = [0.0, 0.0]\nlanes = [2.0]\nspeed = 8.0");
        assert_eq!(streets(&good), Vec::<String>::new());
        let bad = good.replace("[\"a\", \"b\"]", "[\"a\", \"c\"]").replace("lanes = [2.0]", "lanes = [4.0, 2.0]");
        let p = streets(&bad).join("\n");
        assert!(p.contains("«c», que no existe") && p.contains("`lanes`"), "{p}");
        let short = good.replace("stop_before = [0.0, 0.0]", "stop_before = [40.0, 39.0]");
        assert!(streets(&short)[0].contains("solo quedan 1 m"), "{:?}", streets(&short));
    }

    /// Un solo sentido y carriles distintos en cada uno.
    #[test]
    fn mistakes_in_one_way_streets_are_explained() {
        let with = |rest: &str| streets(&format!("{TWO}\n[[street]]\nname = \"Mayor\"\nthrough = [\"a\", \"b\"]\nstop_before = [0.0, 0.0]\nspeed = 8.0\n{rest}"));
        for good in ["one_way = true\nlanes = [0.0]", "one_way = true\nlanes = [-1.6, 1.6]", "lanes = [0.0, 3.3]\nlanes_back = [3.3]\nroom_back = [[1.0, 0.8]]"] {
            assert_eq!(with(good), Vec::<String>::new(), "{good}");
        }
        for (bad, why) in [
            ("lanes = [0.0]", "desde el centro"),
            ("one_way = true\nlanes = [1.6, -1.6]", "de izquierda a derecha"),
            ("one_way = true\nlanes = [0.0]\nlanes_back = [3.0]", "no lleva `lanes_back`"),
            ("lanes = [0.0, 3.3]\nlanes_back = [1.0]", "se pisan"),
            ("lanes = [2.0]\nroom_back = [[1.0, 0.8]]", "`room_back`"),
            ("one_way = true\nlanes = [0.0]\n[[bus_stop]]\nstreet = \"Mayor\"\nsection = 0\nbackwards = true\nat = [40.0, 6.0]", "que es de un sentido"),
        ] {
            let p = with(bad).join("\n");
            assert!(p.contains(why), "{bad}: {p}");
        }
    }

    /// Todas las ciudades instaladas se abren, y la de ejemplo está siempre.
    #[test]
    fn every_installed_city_opens() {
        let all = installed();
        assert!(all.iter().any(|c| c == FALLBACK), "falta ciudades/{FALLBACK}");
        for id in all {
            let c = City::load(&cities_dir().join(&id)).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert_eq!(c.id, id);
        }
    }

    #[test]
    fn points_belong_to_the_nearest_district() {
        let c = City::load(&cities_dir().join(FALLBACK)).unwrap();
        for (i, z) in c.zones.iter().enumerate() {
            let [x0, z0, x1, z1] = z.rect();
            assert_eq!(c.zone_at([(x0 + x1) / 2.0, (z0 + z1) / 2.0]), Some(i));
        }
        assert_eq!(c.zone_at([-900.0, 40.0]), None);
        assert!(c.zones[c.nearest_zone([-900.0, 40.0])].coord.x <= c.zones.iter().map(|z| z.coord.x).min().unwrap());
    }
}
