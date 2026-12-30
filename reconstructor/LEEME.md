# Reconstructor: copiar un edificio de verdad

Herramientas para medir un sitio real, modelarlo en Blender y compararlo con fotos. **No fabrica ciudades solo**: reúne los datos y comprueba el resultado; los edificios se modelan a mano.

Es [city-reconstruction](https://github.com/rubmoyanop/city-reconstruction), de Rubén Moyano ([licencia MIT](LICENSE)). Su guía es el [README](README.md) y el método, [METODO.md](METODO.md). El juego no lo usa ni lo necesita: solo lee los modelos y mapas que salgan de aquí.

## Qué hace falta
Node 22.18 o más, [uv](https://docs.astral.sh/uv/) y, para modelar, Blender. Dentro de esta carpeta, `npm ci` una vez.

## Con las ciudades del juego
Todo desde `reconstructor/`. Lo que se descarga y se genera queda en `data/`, que no va al repositorio.

| Orden | Qué da |
| :--- | :--- |
| `npm run dossier -- data/mi-zona.json --fotos 2` | Planta del Catastro sobre la foto aérea, y fotos libres del sitio |
| `npm run alturas -- data/dossiers/mi-zona --mds` | Alto de cada edificio, medido con láser por el IGN |
| `npm run alturas -- data/mi-edificio.json --mds` | Lo mismo, por trozos dibujados a mano: torre, nave, cúpula… |
| `npm start -- --zona mi-zona "Plaza de Belluga, Murcia"` | Abre Google Street View y apunta desde dónde se mira |
| `npm run open-city -- toma.json ../ciudades/murcia` | La misma cámara, en el juego. Sabe situarse en Murcia y Santander |
| `npm run comparar -- antes despues --fotos fotos` | Una página para pasar de una imagen a otra |

- **Las imágenes de Google son solo para mirar.** No se publican ni se saca de ellas nada que entre en el juego (texturas, modelos). Para eso están las fotos libres del dossier.
- El dossier consulta OpenStreetMap. Lo que se copie de ahí obliga a la licencia ODbL: ver [FUENTES_Y_LICENCIAS.md](../docs/FUENTES_Y_LICENCIAS.md).
- Palma está girada 41,5° y con su propio terreno: las alturas funcionan, pero `open-city` aún no sabe situar cámaras.

## Lo que no está aquí
Los ejemplos (`examples/`, 91 MB de Albacete) y las tres pruebas que los usan. Por eso no funcionan `npm run feria`, `npm run visor` ni `npm run lidar -- --muestra`, y fallan los enlaces de su guía que llevan a ellos. Están en su repositorio.

## Ponerlo al día
**No se cambia nada en esta carpeta, salvo este LEEME.** Los cambios se hacen en [nuestra copia](https://github.com/NicoRuedaA/city-reconstruction), al lado de open-city, y `tools/sincronizar.sh` trae su rama `main`. Cada cambio se manda además como PR al [original](https://github.com/rubmoyanop/city-reconstruction).

Lo nuevo de su autor no entra solo. `sincronizar.sh` avisa si hay algo; después de mirarlo, se acepta con `git -C ../city-reconstruction merge upstream/main` y se vuelve a sincronizar. En una copia recién bajada, antes hay que decirle cuál es el original: `git -C ../city-reconstruction remote add upstream https://github.com/rubmoyanop/city-reconstruction`.

Hoy no hay diferencias con el original. Rubén aceptó el 2026-12-30 lo que habíamos añadido ([PR 1](https://github.com/rubmoyanop/city-reconstruction/pull/1)): medir sin descargas grandes (`--mds`), comparar carpetas y un arreglo en la captura de Street View.
