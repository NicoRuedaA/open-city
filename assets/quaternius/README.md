# Armas Quaternius (CC0)

Armas del jugador (teclas 1/2/3) de [Quaternius](https://quaternius.com),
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

## Regenerar

```sh
python3 tools/quaternius/import.py
```

Descarga de Poly Pizza con timeout de 30 s, verifica el SHA-256 de cada
fuente contra el hash fijado en el script (falla si la fuente cambia) y
reescribe los GLB y `manifiesto.json` (procedencia, URLs, hashes de
fuente y de salida). Caché en `.cache/quaternius/`. Los binarios van
por Git LFS (`*.glb`).
