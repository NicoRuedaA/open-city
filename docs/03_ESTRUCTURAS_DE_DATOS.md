# 03. Estructuras de Datos Clave

## 1. Direccionamiento Espacial y Trazado Urbano

### 1.1 Ejes, chunks y distritos
- **Ejes del mundo:** `+Y` arriba, `+X` Este, `−Z` Norte (`+Z` Sur). `1 unidad = 1 metro`.
- **Chunk:** celda de streaming de 64 m × 64 m. `ChunkCoord` es **global**.
- **Distrito:** 4 × 4 chunks = **256 m × 256 m**. Se deriva del chunk: `district = (chunk.x.div_euclid(4), chunk.z.div_euclid(4))`.

Para evitar pérdida de precisión en coma flotante (`f32`) en ciudades de varios kilómetros, las posiciones se expresan como índice entero de chunk y desplazamiento local.

```rust
pub const CHUNK_SIZE_M: f32 = 64.0;
pub const DISTRICT_SIZE_CHUNKS: i32 = 4;   // 256 m por lado
pub const MODULE_SIZE_M: f32 = 16.0;
pub const DISTRICT_SIZE_MODULES: u8 = 16;  // 256 m / 16 m

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DistrictCoord { pub x: i32, pub z: i32 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkCoord { pub x: i32, pub z: i32 } // Global

/// Módulo de 16 m dentro de su distrito. Rango 0..=15 en cada eje,
/// con origen en la esquina de x y z mínimos del distrito (noroeste).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ModuleCoord { pub mx: u8, pub mz: u8 }

#[derive(Debug, Clone, Copy)]
pub struct WorldPos {
    pub chunk: ChunkCoord,
    pub local: [f32; 3], // Metros dentro del chunk; X y Z en [0.0, 64.0)
}
```

### 1.2 Viales y manzanas
- Son módulos de vial los que cumplen `mx ∈ {0, 8}` o `mz ∈ {0, 8}`.
- Cada linde entre distritos tiene exactamente un vial de 16 m: el de la columna/fila 0 del distrito situado al Este/Sur. El vial interior (índice 8) divide el distrito en **4 manzanas**.
- **Viales de linde Este y Sur:** mientras no exista el distrito vecino al Este o al Sur, el distrito genera su vial de linde (columna/fila 16 de su rejilla, `EDGE_ROAD_INDEX`) para dar acceso a las parcelas con fachada a ese linde: 60 + 33 = 93 celdas de vial (`district_street_cells`). Cuando el vecino exista, ese vial es su columna/fila 0 y no se duplica.
- **Manzana:** módulos 1–7 o 9–15 de cada eje = 7 módulos = **112 m × 112 m** (12.544 m²). Separación entre ejes de viales: 128 m.
- **Sección tipo del vial (16 m):** acera 3 m + calzada 10 m + acera 3 m. Cada acera cumple el ancho libre mínimo de 1,80 m del itinerario peatonal accesible (Orden TMA/851/2021, art. 5).
- El grafo de carriles y la red de aceras se generan a partir de los módulos de vial (sección 7).

**Disposición de referencia por manzana** (no obligatoria; demuestra que la rejilla funciona y que cada parcela tiene fachada a vial):

| Elemento | Unidades | Superficie |
| :--- | :--- | :--- |
| Parcelas 32×32 m (4 en esquina + 4 intermedias, una por lado) | 8 | 8.192 m² |
| Parcelas 16×16 m (una por lado) | 4 | 1.024 m² |
| Patio interior de manzana | 13 módulos | 3.328 m² |
| **Total manzana** | | **12.544 m²** |

Por distrito (4 manzanas): 32 parcelas de 32×32 m y 16 parcelas de 16×16 m.

### 1.3 Colocación de parcelas
- Una parcela ocupa un cuadrado de 1, 2 o 4 módulos de lado (16, 32 o 64 m). Se sitúa por su módulo de mínimos `(mx, mz)`.
- Debe quedar dentro de una manzana: no pisa módulos de vial ni se solapa con otra parcela.
- **Regla de fachada:** el lado de la parcela hacia el que mira la fachada (`facing`) debe lindar con un módulo de vial en toda su longitud.
- **Orientación:** la fachada se modela hacia `−Z` local (documento 04 §2). `facing` indica la dirección del mundo a la que apunta tras rotar sobre `+Y` (regla de la mano derecha): `North` = 0°, `East` = −90°, `South` = 180°, `West` = +90°.
- **Chunk propietario:** es el chunk que contiene la esquina de mínimos de la parcela. Una parcela puede ocupar varios chunks. Se carga si alguno de ellos está activo, y sus deltas se guardan en el log de su chunk propietario (sección 6).

### 1.4 Cotas del terreno
- Cada registro de distrito contiene una rejilla de **17 × 17 cotas** (m) en las esquinas de los módulos. Las cotas de los bordes deben coincidir con las del distrito vecino (comprobación en CI).
- Viales y aceras interpolan bilinealmente las cotas.
- **Cota base de la parcela:** cota interpolada en el portal de acceso principal. El `Y = 0.0` local de la parcela coincide con ella.
- La diferencia máxima de cota dentro de la huella de una parcela se limita con `max_footprint_slope_m` (documento 06).
- Fases 1 y 2: todas las cotas valen `0.0`.

## 2. Identificadores Deterministas
```rust
/// XXH64 (semilla 0) sobre los bytes en little-endian de
/// (district.x: i32, district.z: i32, mx: u8, mz: u8), en ese orden.
pub struct ParcelId(pub u64);
```
- El algoritmo es fijo y no depende de `std::hash::DefaultHasher`, cuyo algoritmo no está garantizado entre versiones de Rust.
- `city_types` incluye un test con vectores de prueba (entrada -> `ParcelId` esperado) que protege el cálculo ante cambios.
- **Nombre de carpeta y código de reserva:** `d<district.x>_<district.z>_m<mx:02>_<mz:02>`. Ejemplos: `d0_0_m01_01`, `d-1_2_m09_03`. `city_tools` comprueba que el nombre de la carpeta coincide con las coordenadas declaradas en `manifest.toml`.

## 3. Definición de Parcela, Portales y Edificio (`ParcelDef`)
```rust
pub enum ParcelSize { S16, S32, S64 } // 1, 2 o 4 módulos de lado
pub enum Facing { North, East, South, West }

pub struct ParcelPlacement {
    pub district: DistrictCoord,
    pub module: ModuleCoord, // Esquina de mínimos
    pub size: ParcelSize,
    pub facing: Facing,
}

pub struct PortalDef {
    pub uid: u32,
    pub local_pos: [f32; 3],              // Umbral a cota Y = 0.0 local en accesos de calle
    pub connects_rooms: [Option<u32>; 2], // None = exterior (acera), Some(id) = habitación interior
    pub is_open: bool,
    pub nav_offmesh_link: Option<([f32; 3], [f32; 3])>, // Enlace explícito acera <-> NavMesh interior
}

pub enum BuildingSource {
    /// El generador produce el edificio completo (exterior en 3 LOD, interior,
    /// colisión, grafo estructural, portales, volúmenes de habitación y enlaces
    /// de navegación) a partir de los kits de `assets/prefabs/`.
    Procedural { archetype: BuildingArchetype, seed: u64, generator_version: u32 },
    /// Archivos del autor en la carpeta de la parcela; grafo estructural y portales en `manifest.toml`.
    Handcrafted,
    /// Manzana/edificio real (docs/PLAN_IMPORTAR_MAPA.md): huella y plantas de datos externos
    /// (Catastro INSPIRE BU) en el manifiesto; la geometría la genera `city_procgen` como en
    /// una parcela procedural. La clase de tamaño (16/32/64) es la que cubre la manzana y la
    /// fachada principal se alinea a −Z local girando la huella.
    Imported { seed: u64, generator_version: u32, place: String, buildings: Vec<ImportedBuilding> },
}

pub struct ParcelDef {
    pub id: ParcelId,               // Calculado a partir de `placement` (sección 2)
    pub placement: ParcelPlacement,
    pub source: BuildingSource,
}
```
- La combinación «exterior manual + interior procedural» no se admite en esta versión. Una parcela es íntegramente procedural o íntegramente manual.
- Validación: un `PortalDef` con `connects_rooms == [None, None]` es inválido. Toda parcela tiene al menos un portal de acceso desde el exterior en el lado `facing`.

## 4. Contrato del Generador Procedural (`city_procgen`)
Un edificio `Procedural` produce en tiempo de carga **los mismos datos que uno `Handcrafted`**: mallas de los 3 LOD exteriores e interior, colisionadores, `StructuralNode`, `PortalDef`, volúmenes de habitación y enlaces de navegación.

Reglas de determinismo:
1. La salida es función pura de `(archetype, seed, generator_version, size)`, sin dependencia de plataforma ni del orden de ejecución de hilos.
2. Todo cambio que altere la salida (código del generador o kits de `assets/prefabs/` que usa) incrementa `generator_version`.
3. El PRNG es ChaCha8 (`rand_chacha`, versión fijada en `Cargo.lock`), inicializado con `seed`.
4. Aritmética en coma flotante: solo suma, resta, multiplicación, división y raíz cuadrada, que IEEE 754 exige redondear de forma exacta. Las funciones trascendentes se calculan con la crate `libm` (implementación en software), no con la biblioteca matemática de la plataforma.
5. Prohibido iterar `HashMap`/`HashSet` para producir la salida. Se usan `Vec` ordenados o `BTreeMap`.
6. La validez de los deltas guardados se decide por `structural_hash` (sección 5.4), igual que en las parcelas manuales.

## 5. Grafo de Integridad Estructural (DAG de Destrucción)

### 5.1 Estructura
```rust
pub struct StructuralNodeId(pub u32);

pub enum NodeState { Intact, Damaged, Collapsed }

pub struct StructuralNode {
    pub id: StructuralNodeId,
    pub gltf_mesh_node: String,          // Ej: "struct_012_mesh" en exterior_lod0.glb / interior.glb
    pub gltf_collider_node: String,      // Ej: "struct_012_col" en collision.glb
    pub hp: f32,
    pub max_hp: f32,
    pub is_load_bearing: bool,           // Pilar, forjado o muro de carga
    pub is_ground_anchor: bool,          // Cimentación: no depende de otros nodos
    pub supports: Vec<StructuralNodeId>, // Nodos que apoyan en este
    pub state: NodeState,
    pub fracture_prefab: Option<String>,
}
```
- **Índice inverso:** al cargar se construye `supported_by` invirtiendo `supports`. No se persiste.
- **Identificador en glTF:** `<id>` en `struct_<id>_mesh` / `struct_<id>_col` se interpreta como `u32`. El relleno con ceros es opcional y se ignora.

### 5.2 Reglas de validación (CI y carga)
1. El grafo `supports` es acíclico.
2. Un nodo `is_ground_anchor` tiene `supported_by` vacío.
3. Un nodo que no es anclaje tiene `supported_by` no vacío y es alcanzable desde al menos un anclaje siguiendo `supports`.
4. Un nodo con `supports` no vacío tiene `is_load_bearing = true` (un elemento no portante, como tabiques o cerramientos, no puede apoyar a otros).
5. Cada `struct_<id>_mesh` tiene su `struct_<id>_col` y viceversa (documento 04 §5).

### 5.3 Estados y colapso
| Estado | Condición |
| :--- | :--- |
| `Intact` | `hp > damaged_hp_ratio × max_hp` |
| `Damaged` | `0 < hp ≤ damaged_hp_ratio × max_hp` |
| `Collapsed` | `hp ≤ 0`, o nodo no anclaje con todos sus `supported_by` en `Collapsed` |

`damaged_hp_ratio` se fija en `budgets.toml` (documento 06).

**Estabilidad por contactos (generador v12):** si el nodo declara cajas (`boxes` en el manifiesto: centro, tamaño y giro), la regla anterior se sustituye por el cálculo de `city_sim::stability`. Dos piezas que se tocan quedan conectadas; las de la base están ancladas al terreno. Una pieza cae si no tiene camino hasta el suelo, si ese camino acumula más voladizo que `max_overhang_m` (3,5 m; lo apoyado encima no suma) o si soporta más de `max_load_ratio` (2,5) veces la carga que tenía con el edificio intacto. El edificio intacto es siempre estable. El derrumbe avanza por oleadas (`wave_ticks`, 6 pasos ≈ 0,1 s). Tests: `crates/city_stream/tests/fase4_derrumbe.rs`.

**Colapso:** al pasar a `Collapsed` se desactivan a la vez la entidad visual (`gltf_mesh_node`, en todos los LOD que la contengan) y su colisionador (`gltf_collider_node`) en Avian3D. Se instancian los escombros físicos con reposo (`sleep`) y se encola la comprobación de estabilidad de los nodos de `supports`. Durante la simulación en vivo, la cola respeta el **presupuesto máximo de colapsos por *tick*** (`budgets.toml`).

### 5.4 Huella estructural (`structural_hash`)
XXH64 (semilla 0) sobre la serialización canónica del grafo: nodos ordenados por `id` y, por cada nodo, en little-endian, `id: u32`, `max_hp: f32`, `is_load_bearing: u8`, `is_ground_anchor: u8`, `supports.len(): u32` y los `supports` ordenados (`u32`). La calcula `city_tools` (CI) y `city_stream` (carga), tanto para parcelas manuales como procedurales.

## 6. Persistencia y Red mediante Deltas (`ChunkDeltaLog`)

> **Escombros (docs/DECISIONES_FASE1.md, decisión 2.20):** el archivo de guardado del chunk (`OCSV`) contiene el `ChunkDeltaLog` y, aparte, la posición de los escombros en reposo. Los escombros son estado local: no forman parte del `ChunkDeltaLog` ni se sincronizan por red.
El estado modificado del mundo nunca sobrescribe los assets base. Se registra como un flujo de eventos agrupado por chunk propietario (sección 1.3):

```rust
pub enum WorldDelta {
    NodeDamaged   { parcel_id: ParcelId, node_id: StructuralNodeId, hp: f32 }, // hp absoluto (idempotente)
    WallBreached  { parcel_id: ParcelId, node_id: StructuralNodeId, impulse: [f32; 3] }, // Colapso directo por daño
    PropDestroyed { parcel_id: ParcelId, prop_uid: u64 },
    DoorStateChanged { parcel_id: ParcelId, portal_uid: u32, is_open: bool },
}

pub enum DeltaOrigin { Local, Server, Client(u64) }

pub struct DeltaRecord {
    pub seq: u64,   // Secuencia monótona creciente dentro del chunk
    pub tick: u64,  // Tick de simulación del evento
    pub origin: DeltaOrigin,
    pub delta: WorldDelta,
}

pub struct ChunkDeltaLog {
    pub chunk: ChunkCoord,
    pub revision: u64,
    pub structural_hashes: Vec<(ParcelId, u64)>, // structural_hash de cada parcela con registros
    pub records: Vec<DeltaRecord>,
}
```
- **Colapsos en cascada:** no se registran. Se recalculan de forma determinista con la regla de estabilidad (sección 5.3).
- **Reproducción:** (1) se descartan, con aviso en el registro, los registros de toda parcela cuyo `structural_hash` guardado no coincida con el de la parcela cargada; (2) se aplican los restantes por `seq` ascendente; (3) se resuelven todas las cascadas **sin presupuesto por *tick*** antes de que la parcela se haga visible o colisionable.
- **Guardar partida:** los registros se sacan del estado de cada parcela en ese momento, no de una lista de sucesos (docs/DECISIONES_FASE1.md, decisión 2.41). Un archivo por chunk con cambios.

## 7. Tráfico y Navegación
- **Vehículos:** grafo dirigido de carriles (`LaneId`, `waypoints`, `next_lanes`, `speed_limit`, `occupied_by`) generado a partir de los módulos de vial (sección 1.2) y actualizado en sistemas ECS desacoplados del render.
- **Peatones, grafo jerárquico:**
  - **Nivel 1 (regiones):** los nodos son las regiones navegables: tramos de acera por módulo de vial y *NavMesh* por planta de cada edificio. Las aristas son los `PortalDef` con `nav_offmesh_link` y los pares `nav_link_<id>_a/_b` (escaleras, umbrales). Búsqueda A*.
  - **Nivel 2 (local):** ruta dentro de la *NavMesh* de cada región, calculada por el *backend* (documento 02 §4).
- **Navegación dinámica:** ante `WallBreached` o asentamiento de escombros, las teselas afectadas de la *NavMesh* local se marcan como sucias (*dirty*) y se regeneran. Si el hueco comunica dos regiones, se añade una arista dinámica en el Nivel 1.
