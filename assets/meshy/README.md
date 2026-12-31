# Modelos Meshy de Nico

Props y vehículos de la Plaça d'Espanya generados por Nico con **Meshy**,
con **plan Pro y permiso comercial confirmado por él el 2026-12-19**.
No son CC0 ni assets procedurales del proyecto; no reutilizar fuera de
las condiciones de su plan sin confirmarlo con él.

| Modelo | Qué es | Dims (m) | Tris hi / lo | Instancias en la plaza |
| :--- | :--- | :--- | :--- | :--- |
| `bus` | Bus EMT articulado verde/blanco | 12,2 × 3,25 × 2,55 | 35.626 / 11.880 | 1, circulando y parando en marquesinas |
| `tren` | Coche-tranvía de Sóller con pantógrafo | 7,6 × 5,3 × 2,35 | 34.000 / 11.951 | 4 en convoy, con parada en andén |
| `taxi` | Taxi | 4,35 × 1,55 × 1,89 | 15.394 / 7.119 | 1 en el tráfico |
| `marquesina` | Marquesina de setas con tótem | 9,6 × 2,65 × 1,22 | 20.000 / 3.500 | 5 paradas de les Avingudes |
| `banco` | Banco de listones | 1,9 × 0,8 × 0,81 | 14.000 / 1.663 | 15 |
| `farola` | Farola alta con brazos | 1,13 × 7,6 × 0,75 | 9.000 / 1.500 | 16 |
| `reloj` | Reloj-barómetro | 3,07 × 4,8 × 3,03 | 20.000 / 6.988 | 1, explanada este (430, 161) |
| `estatua` | Estatua ecuestre de Jaume I (remesh quad 2026-12-20) | 3,09 × 4,6 × 2,93 | 21.838 / 7.999 / 2.999 (hi/mid/lo) | 1, sobre el monumento |
| `laurel` | Estatua a pie con laurel bajo la ecuestre | 1,52 × 3,5 × 0,76 | 21.498 / 7.996 / 2.998 (hi/mid/lo) | 1, cara sur del monumento |

## Archivos

- `<modelo>.glb`: GLB limpio para Bevy 0.20, sin extensiones requeridas,
  con los nodos `<modelo>-hi` y `<modelo>-lo` en la escena (las dos
  estatuas traen además `<modelo>-mid`). El juego muestra uno u otro
  según la distancia a cámara (`city_render::meshy`, con histéresis
  de 2 m): banco 20 m, farola 30 m, marquesina/laurel 40 m (laurel
  pasa a `lo` a 100 m), taxi 45 m, bus/tren/reloj/estatua 60 m
  (estatua pasa a `lo` a 150 m). Las normales de farola, banco, taxi y
  bus van en `VEC3` float32: `bevy_gltf` 0.20 no admite las `BYTE`
  normalizadas y las cambiaba por normales planas (2026-12-31).
- `tex/<modelo>_color.ktx2`: textura de color en KTX2/BC7 con
  supercompresión zstd, como Rocketbox. Residente GPU total ≈ 26 MB.
- `tex/bus_quemado.ktx2`: autobús calcinado, con las ventanas huecas. La
  genera `tools/meshy/quema_bus.py` a partir de `bus.glb`.
- `manifiesto.json`: procedencia, hash SHA-256 de cada GLB fuente,
  dimensiones medidas y presupuestos. Lo comprueba
  `cargo run -p city_tools -- validate` (comprobación 9).

Convención de los modelos: origen en el suelo (y = 0), metros, eje largo
en X. En vehículos el frente mira a +X y las puertas quedan a +Z; en
marquesina y banco el frente abierto mira a +Z. La estatua trae el
caballo en diagonal (cabeza hacia +X/−Z) y se gira al colocarla.

Presupuesto (en `crates/city_tools/budgets.toml`): LOD0 ≤ 36.000
triángulos, LOD1 ≤ 12.000, textura residente ≤ 6 MB por modelo y
≤ 35 MB en total (PROVISIONAL desde las estatuas remesheadas a 2K,
antes 33 MB; con los 9 van ~34,6 MB). Los binarios van por Git LFS
(`*.glb`, `*.ktx2`).

## Regenerar

La fuente son los GLB procesados de Nico (malla hi + lo diezmada con
textura JPEG embebida, a escala en metros). La importación extrae la
textura a KTX2/BC7, expone el nodo `lo` en la escena y genera el
manifiesto. Dos correcciones de mapeo (2026-12-20): la fuente trae el
UV en convención Blender sin voltear a glTF —la textura salía
espejada en vertical en los 8 modelos— y el `lo` de tren, taxi,
banco y reloj venía diezmado cruzando costuras UV (área UV 16-67x el
atlas); el importador voltea V y regenera esos `lo` diezmando el
`hi` con Blender (`tools/meshy/decimate_lo.py`). `validate` rechaza
área UV total > 1,5 por malla.

```sh
python3 tools/meshy/import.py <dir-con-bus.glb-tren.glb-...>
cargo run -p city_tools -- validate
```

Las dos estatuas vinieron como FBX quad + albedo 4096², no como GLB
hi/lo, y tienen pipeline propio: la a pie cierra el hueco de 4
aristas, unifica el winding, escala a 3,50 m con la base de roca en
y=0 y frente a +Z; la ecuestre (remesh quad del 2026-12-20, malla
cerrada) escala a 4,60 m con la base en y=0, girada 180° en planta
para dejar el caballo en diagonal como la anterior. Ambas diezman mid ~8.000 / lo ~3.000 sin cruzar
costuras UV y dejan el albedo a 2048² KTX2/BC7
(normal/metallic-roughness descartados, como en el resto).
`import.py` conserva sus entradas del manifiesto al regenerar.

```sh
python3 tools/meshy/import_laurel.py <laurel.fbx> <albedo.png>
python3 tools/meshy/import_estatua.py <estatua.fbx> <albedo.png>
```

Requiere `ffmpeg` y `toktx`/`ktx` de KTX-Software (`OC_KTX_BIN`, PATH o
la caché del importador Rocketbox en `.cache/rocketbox/`).

## Manchas del taxi

Algunos triángulos de la chapa apuntaban a la parte de la textura que es de las
ventanillas y salían negros. `tools/meshy/limpia_taxi.py` los manda a una zona
blanca. Si se vuelve a importar el taxi, hay que pasarlo otra vez.
