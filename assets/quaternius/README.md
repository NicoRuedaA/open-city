# Modelos Quaternius (CC0): armas e interior

Armas del jugador (teclas 1/2/3) y cocina/baño de los pisos tipo héroe
de [Quaternius](https://quaternius.com),
licencia **CC0-1.0** (dominio público,
https://creativecommons.org/publicdomain/zero/1.0/): uso y redistribución
libres, atribución no obligatoria (queda registrada aquí, en
`manifiesto.json` y en `CREDITS.md`).

Licencia verificada en la ficha de Poly Pizza de cada modelo el
2026-12-20: «Public Domain (CC0)», modelos de 2021/2022. Son anteriores
al cambio de licencia de Quaternius a QAL (2026, sin redistribución de
assets); el CC0 ya concedido sobre estos modelos es irrevocable, así
que pueden vivir en este repo abierto. No descargar packs nuevos de
Quaternius sin revisar la licencia de su ficha.

| Archivo | Modelo | Fuente | Tris |
| :--- | :--- | :--- | ---: |
| `rifle.glb` | Assault Rifle (Ultimate Guns Pack) | https://poly.pizza/m/fpLucho45C | 1.388 |
| `pistol.glb` | Pistol (Ultimate Guns Pack) | https://poly.pizza/m/J3i9KDQ3kt | 968 |
| `launcher.glb` | Rocket Launcher (suelto; el pack no trae lanzamisiles) | https://poly.pizza/m/GCqUvqleqN | 1.228 |

Pack: https://poly.pizza/bundle/Ultimate-Guns-Pack-cpgUfI4t2F (25 armas,
FBX/GLB, CC0).

## Convención y modificaciones

Los GLB vienen con la boca hacia +X, arriba +Y y escala propia de
autor; `city_app::weapon` los instancia con escala a metros (rifle
0,93 m, pistola 0,22 m, lanzamisiles 1,08 m adelgazado en Y/Z) y giro
para mirar a −Z, alineados con los agarres IK existentes. Rifle y
pistola van con los bytes originales; el lanzamisiles se recolorea en
el importador (rojo de juguete -> verde oliva, anillos claros -> metal
oscuro), única modificación. El misil en vuelo (cuerpo, ojiva, aletas,
llama y estela) es procedural propio.

## Cocina y baño (Ultimate House Interior Pack)

Nevera, horno, fregadero, bañera, WC, lavabo, lavadora y toallero de
los pisos tipo héroe de planta baja del frente de la plaza
(`city_render::interior`: `d1_0_m01_06`, `d1_0_m03_06`, `d1_0_m09_14`,
`d1_0_m14_09`), en el cuadrante que el generador deja libre en planta
baja. El resto de plantas lleva cocina/baño procedural propio
(`city_procgen` v10).

Pack: https://quaternius.com/packs/ultimatehomeinterior.html (123
modelos, licencia **CC0** en la ficha del pack). La descarga directa
del pack es una carpeta de Google Drive con la cuota excedida el
2026-12-20 («Quota exceeded»), así que las piezas se bajan sueltas de
Poly Pizza, cada una con «Public Domain (CC0)» verificado en su ficha
ese día:

| Archivo | Modelo | Fuente | Dims (m) | Tris hi/lo |
| :--- | :--- | :--- | :--- | ---: |
| `cocina_nevera.glb` | Kitchen Fridge | https://poly.pizza/m/8sjRm8fnHh | 0,75 × 1,91 × 0,75 | 404/181 |
| `cocina_horno.glb` | Oven (Kitchen_Oven_Large) | https://poly.pizza/m/VNjPRwui7t | 0,62 × 0,84 × 0,57 | 528/237 |
| `cocina_fregadero.glb` | Kitchen Sink | https://poly.pizza/m/VZCFQj3C7Q | 0,62 × 1,18 × 0,69 | 444/199 |
| `bano_wc.glb` | Toilet (Bathroom_Toilet) | https://poly.pizza/m/WAu50yGFVt | 0,42 × 0,67 × 0,59 | 402/180 |
| `bano_banera.glb` | Bathtub (Bathroom_Bathtub) | https://poly.pizza/m/wrOzCX3k48 | 1,70 × 0,55 × 0,70 | 248/110 |
| `bano_lavabo.glb` | Bathroom Sink | https://poly.pizza/m/OMCJDgMUui | 0,60 × 0,63 × 0,35 | 350/157 |
| `bano_lavadora.glb` | Washing Machine | https://poly.pizza/m/UFxsKNSl8W | 0,60 × 0,68 × 0,62 | 304/136 |
| `bano_toallero.glb` | Towel Rack (Bathroom_Towel) | https://poly.pizza/m/8R9fXwL11r | 0,55 × 0,30 × 0,08 | 192/86 |

Convención como los muebles Poly Haven: origen en el suelo centrado en
x/z, metros, frente hacia +Z, nodos `<nombre>-hi`/`-lo` (lo diezmado
al 45 %, cambio a 25 m). Modificaciones: escala de autor (~1,8x el
tamaño real; la nevera medía 3,3 m) normalizada a metros con Blender
(`tools/quaternius/blender_process.py`) y recoloreo de materiales —la
porcelana de autor es gris medio y en la luz del juego se leía sucia—
a porcelana clara, salvia y tonos apagados (`INTERIOR_RECOLOR` en el
importador). Sin texturas: color plano. Presupuesto en
`crates/city_tools/budgets.toml`, comprobación 11 de `validate`.

## Regenerar

```sh
python3 tools/quaternius/import.py
```

Descarga de Poly Pizza con timeout de 30 s, verifica el SHA-256 de cada
fuente contra el hash fijado en el script (falla si la fuente cambia),
normaliza el interior con Blender y reescribe los GLB y
`manifiesto.json` (procedencia, URLs, hashes de fuente y de salida,
dimensiones y tris hi/lo). Caché en `.cache/quaternius/`. Requiere
`blender` para el interior. Los binarios van por Git LFS (`*.glb`).
