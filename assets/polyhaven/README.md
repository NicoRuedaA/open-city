# Muebles Poly Haven (CC0)

Muebles de interior de [Poly Haven](https://polyhaven.com) con licencia
**CC0** (https://polyhaven.com/license): uso libre, atribución no
obligatoria (queda registrada abajo y en `manifiesto.json`). Amueblan la
habitación piloto de la planta baja de la parcela `d1_0_m05_14`
(`city_render::polyhaven`): salón-comedor con rincón de cama para juzgar
los muebles en el juego. Poly Haven no tiene cocina, baño ni alfombras:
la cocina/baño de los pisos tipo héroe del frente son Quaternius CC0
(`assets/quaternius/`, `city_render::interior`), el resto de plantas
lleva cocina/baño procedural propio (`city_procgen` v10) y la alfombra
de la habitación es procedural.

| Modelo | Poly Haven | Autoría | Dims (m, ancho × alto × fondo) | Tris hi / lo | Texturas |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `sofa` | [sofa_03](https://polyhaven.com/a/sofa_03) | Fran Calvente | 2,73 × 1,12 × 0,93 | 8003 / 3000 | nor 1024², diff 2048², arm 512², diff 512² |
| `mesa_baja` | [modern_coffee_table_01](https://polyhaven.com/a/modern_coffee_table_01) | Amin | 0,60 × 0,39 × 1,20 | 4504 / 1800 | nor 1024², diff 1024², arm 512² |
| `mueble_tv` | [modern_wooden_cabinet](https://polyhaven.com/a/modern_wooden_cabinet) | Patrik Pangerl | 2,44 × 0,68 × 0,52 | 11998 / 3998 | nor 1024², diff 2048², arm 512² |
| `tv` | [Television_01](https://polyhaven.com/a/Television_01) | Gabriel Radić | 0,60 × 0,46 × 0,47 | 1918 / 900 | nor 512², diff 1024², arm 512² |
| `estanteria` | [wooden_bookshelf_worn](https://polyhaven.com/a/wooden_bookshelf_worn) | Ulan Cabanilla | 1,37 × 2,06 × 0,58 | 10106 / 4000 | nor 1024², diff 2048², arm 512² |
| `mesa_comedor` | [dining_table](https://polyhaven.com/a/dining_table) | Aron Łyczek | 2,26 × 0,88 × 1,39 | 1048 / 699 | nor 1024², diff 2048², arm 512² |
| `silla_comedor` | [dining_chair_02](https://polyhaven.com/a/dining_chair_02) | James Ray Cock | 0,43 × 0,97 × 0,58 | 9000 / 2998 | nor 1024², diff 1024², arm 512² |
| `cama` | [GothicBed_01](https://polyhaven.com/a/GothicBed_01) | Kirill Sannikov | 1,49 × 1,53 × 2,04 | 14000 / 4000 | nor 1024², diff 2048², arm 512² |
| `mesilla` | [ClassicNightstand_01](https://polyhaven.com/a/ClassicNightstand_01) | Kirill Sannikov | 0,57 × 0,70 × 0,42 | 2002 / 900 | nor 512², diff 1024², arm 512² |
| `lampara_mesa` | [desk_lamp_arm_01](https://polyhaven.com/a/desk_lamp_arm_01) | Yann Kervran, Kuutti Siitonen | 0,20 × 0,89 × 0,61 | 14999 / 3999 | nor 1024², diff 1024², arm 512² |
| `sillon` | [modern_arm_chair_01](https://polyhaven.com/a/modern_arm_chair_01) | Vibrant Nordic | 0,82 × 1,02 × 0,99 | 8916 / 3000 | nor 512², diff 1024², arm 512², nor 512², diff 1024², arm 512² |
| `lampara_techo` | [modern_ceiling_lamp_01](https://polyhaven.com/a/modern_ceiling_lamp_01) | James Ray Cock | 0,43 × 0,95 × 0,43 | 5602 / 1999 | nor 512², diff 1024², arm 512² |
| `mesa_auxiliar` | [side_table_01](https://polyhaven.com/a/side_table_01) | James Ray Cock | 0,55 × 0,55 × 0,45 | 2756 / 1200 | nor 512², diff 1024², arm 512² |

La TV es de tubo (`Television_01`): Poly Haven no tiene TV plana.

## Archivos

- `<modelo>.glb`: GLB limpio para Bevy 0.20, sin extensiones requeridas,
  con los dos nodos `<modelo>-hi` y `<modelo>-lo` en la escena. El juego
  muestra uno u otro según la distancia a cámara (`city_render::meshy`,
  cambio a 25 m en la habitación piloto).
- `tex/<modelo>_<tipo>.ktx2`: texturas (diff/nor/arm) en KTX2/BC7 con
  supercompresión zstd, como Meshy/Rocketbox. Residente GPU total
  ≈ 59 MB.
- `manifiesto.json`: procedencia CC0, autores, hashes SHA-256 de cada
  fuente descargada, dimensiones medidas y presupuestos. Lo comprueba
  `cargo run -p city_tools -- validate` (comprobación 10).

Convención de los modelos: origen en el suelo (y = 0; la lámpara de techo
en el anclaje, colgando hacia −y), centrado en x/z, metros, frente hacia
+Z (la cama: cabecero a −Z; la mesa baja: eje largo en Z).

Presupuesto PROVISIONAL (2026-12-20, pendiente de aprobación de Nico; en
`crates/city_tools/budgets.toml`): LOD0 ≤ 15.000 triángulos, LOD1 ≤ 4.000,
texturas residentes ≤ 8 MB por modelo y ≤ 64 MB en total. Los binarios
van por Git LFS (`*.glb`, `*.ktx2`).

## Regenerar

Descarga de la API de Poly Haven (glTF 1k/2k, caché en
`.cache/polyhaven/`), procesado con Blender (normalizar origen/frente,
diezmado hi/lo) y extracción de texturas a KTX2/BC7:

```sh
python3 tools/polyhaven/import.py            # todo
python3 tools/polyhaven/import.py --only sofa,cama
cargo run -p city_tools -- validate
```

Requiere red, `blender`, `ffmpeg` y `toktx`/`ktx` de KTX-Software
(`OC_KTX_BIN`, PATH o la caché del importador Rocketbox en
`.cache/rocketbox/`).
