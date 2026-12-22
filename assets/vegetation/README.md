# Vegetación de la Plaça d'Espanya (CC0)

Ficus, palmeras datileras y setos recortados de la plaza con detalle real
a pie de calle, en la convención del proyecto (como Meshy/Poly Haven):
GLB con nodos `<nombre>-hi`/`<nombre>-lo`, texturas externas KTX2/BC7 en
`tex/` compartidas entre modelos, origen en el suelo, metros. Se
instancian desde `city_render::plaza` con LOD por distancia a cámara
(`city_render::meshy::spawn_model`); todas las instancias comparten
escena, mallas y materiales (instanciado automático de Bevy).

| Modelo | Fuente | Licencia | Dims (m) | Tris hi / lo | LOD a |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `ficus0` | [Island Tree 01](https://polyhaven.com/a/island_tree_01) (Poly Haven, escaneado) | CC0-1.0 | 9,49 × 9,02 × 9,52 | 19.356 / 6.889 | 65 m |
| `ficus1` | [Island Tree 02](https://polyhaven.com/a/island_tree_02) (Poly Haven, escaneado) | CC0-1.0 | 10,24 × 8,58 × 10,54 | 19.276 / 6.829 | 65 m |
| `ficus2` | [Island Tree 03](https://polyhaven.com/a/island_tree_03) (Poly Haven, escaneado) | CC0-1.0 | 9,59 × 8,65 × 10,79 | 19.597 / 6.898 | 65 m |
| `palmera` | [Date Palm Tree](https://mint.gg/free-3d-models/date-palm-tree) (Mint) | CC0-1.0 | 1,24 × 1,00 × 1,19 (normalizada; se escala a 13–18 m) | 19.602 / 8.060 | 75 m |
| `seto0` | Topiaria procedural propia, atlas de hojas Poly Haven CC0 | CC0-1.0 | 1,46 × 1,33 × 1,49 | 2.280 / 746 | 45 m |
| `seto1` | Topiaria procedural propia, atlas de hojas Poly Haven CC0 | CC0-1.0 | 1,31 × 1,58 × 1,30 | 2.280 / 746 | 45 m |

CC0 1.0 Universal: https://creativecommons.org/publicdomain/zero/1.0/
(atribución no obligatoria; queda registrada aquí y en `manifiesto.json`).

## Procesado

La geometría viene de la recreación web de la misma plaza
(`vegetacion.bin` cuantizado + texturas `veg-*`), donde ya se hizo el
trabajo de detalle: troncos y ramas escaneados de los ficus diezmados
(≈6.800 tris de tronco en hi), copa reconstruida con ~4.300 tarjetas
pequeñas de racimos de hojas escaneadas muestreadas de la distribución
real del escaneo (atlas diffuse+alpha 2048² del propio modelo, normales
esféricas de copa y AO por profundidad en colores de vértice),
proporciones de ficus mallorquín; palmera a su resolución útil con el
tronco adelgazado, separado y con textura procedural propia de anillos y
cicatrices; setos con núcleo de volumen opaco bajo las tarjetas para que
no se vean huecos ni papel. `tools/vegetation/import.py` reempaqueta eso
a GLB hi/lo (hi = LOD0 web, lo = LOD1 web) + KTX2/BC7 y escribe
`manifiesto.json` con procedencia y hashes SHA-256 de las fuentes.

Presupuesto propio de vegetación (héroe a pie de plaza, 16 ficus + 11
palmeras + 21 setos, LOD por distancia): hi ≤ 20.000 tris, lo ≤ 9.000,
texturas residentes ≤ 32 MB (actual: ≈25 MB GPU). En vista lejana todo
cae a lo: ≈215k tris de vegetación en total. Los binarios van por Git
LFS (`*.glb`, `*.ktx2`).

## Hojas, flores y cortezas del jardín

`tools/vegetation/hojas.py` monta ramitas con hojas sueltas escaneadas de Poly
Haven (CC0) y las guarda en láminas de 2×2. `city_render::plaza::garden` las
reparte sobre setos, bolas y copas. Fuentes y huellas en `manifiesto-hojas.json`.

| Textura | Fuente (Poly Haven, CC0) | Para qué |
| :--- | :--- | :--- |
| `ficus_hojas_diff`, `seto_verde`, `flores` | `periwinkle_plant` | Hoja ovalada de ficus y setos; flor magenta y roja |
| `seto_plata` | `shrub_02` | Mata plateada del monumento |
| `hierba` | `grass_medium_01` | Gramíneas del parterre |
| `platano_*` | `bark_platanus` | Corteza de los plátanos |
| `platano_hojas_diff` | Lámina anterior de los ficus (`island_tree_*`) | Copa de los plátanos |
| `tierra_*` | `park_dirt` | Alcorques y parterres |
| `palmera_tronco_*` | `palm_bark` y dibujo propio | Tronco con cicatrices en relieve |
| `palmera_diff` | La de Mint, con otro color | Palmas y dátiles menos chillones |

## Regenerar

```sh
python3 tools/vegetation/import.py --source <dir con vegetacion.bin y veg-*>
python3 tools/vegetation/hojas.py
```

Requiere `ffmpeg` y `toktx`/`ktx` de KTX-Software (`OC_KTX_BIN`, PATH o
la caché del importador Rocketbox en `.cache/rocketbox/`).
