# City Reconstruction · guía para agentes

City Reconstruction reúne el método de Albacete para reconstruir zonas en 3D con fotografías, Catastro, LiDAR y Blender. Incluye dos estudios de edificios y un escenario de la Feria para Open City. Empieza por el [ejemplo ilustrado](README.md) si necesitas contexto visual. Para elegir qué medir y desde dónde, consulta el [método](METODO.md).

## Antes de trabajar

- Ejecuta los comandos desde la raíz de City Reconstruction, salvo donde se indique otra carpeta. Revisa `git status --short` y conserva los cambios locales. Usa Node.js 22.18 o posterior y `npm ci` en una copia nueva.
- Identifica la ciudad, la zona, la cámara y el resultado solicitado. Una ficha JSON, una referencia de calle, un render de Blender y una captura de Open City son entregables distintos.
- Reutiliza la ficha existente si el objetivo es comparar versiones. Anota qué medidas proceden de cartografía, qué detalles observaste y qué valores estimaste. Guarda una copia de la vista anterior antes de regenerarla.
- Mantén en `data/` las tomas privadas, los índices y las pruebas. Comprueba `git diff --cached --stat` antes de publicar. Para material de ejemplo documenta autor, origen, licencia y transformaciones como en [Feria](docs/feria/README.md).

## Elegir el punto de entrada

| Tarea | Herramienta | Cómo comprobar el resultado |
| --- | --- | --- |
| Revisar la Feria en 3D | [npm run visor](docs/lidar/README.md#explorar-el-recinto-en-3d) | Abre `data/visor/feria.html` y compara la nube con los dos distritos. |
| Reunir fuentes de una zona | [npm run dossier](docs/investigacion/README.md) | Revisa la planta y los errores de cada proveedor. |
| Medir varias fincas | [npm run alturas](tools/zones/alturas.py) | Distingue partes completas, medidas y pendientes. |
| Medir sin LAZ | [npm run alturas -- <dossier> --mds](docs/investigacion/README.md#sin-descargar-laz) | Compara con la ortofoto: el vuelo es el primero. |
| Superponer dos imágenes | [npm run comparar](docs/fotogrametria/README.md) | Revisa relación de aspecto, cámara y dos puntos de control. |
| Revisar GLB y niveles de detalle | [npm run auditar](docs/validacion/README.md) | Examina avisos y cruces de cajas en la escena. |
| Obtener una referencia de calle | [npm start](start.cjs) | Lee la ficha que imprime la terminal y comprueba la imagen si la pediste. |
| Recuperar una toma local | [npm run referencias](tools/zones/references.mjs) | Busca la zona en `data/raw/referencias-zonas.json` o abre el índice HTML. |
| Calcular una cámara sin abrir el juego | [npm run open-city](open-city.mjs) | Comprueba `OC_CAM` y `OC_BENCH_RES` en la salida. |
| Renderizar el recinto | [npm run feria](examples/feria/captura.mjs) | Abre el nuevo PNG de `data/feria/<vista>/`. |
| Medir una pieza con LiDAR | [npm run lidar](docs/lidar/README.md) | Comprueba teselas, puntos de suelo, perfil y alturas por cuerpo. |
| Modificar la puerta didáctica | [puerta.py](examples/feria/puerta.py) | Comprueba los 45 rayos, el GLB y el render desde dos ángulos. |

## Reconstruir un tramo

Lee [el método](METODO.md). Para una tarea compartida prepara [un encargo por pieza](docs/agentes/ENCARGO.md). Usa una carpeta privada por responsable, conserva el estado anterior y evita que varios agentes escriban en el mismo dossier. El coordinador integra una sola vez cada finca y objeto. Al retomar, lee los resultados del disco.

1. Ejecuta `npm run dossier -- examples/calle-ancha/zona.json --fotos 2` o sustituye la ficha por la del encargo. Comprueba `manifest.json`, la planta, la fecha y las licencias. Distingue las fotos de consulta de los archivos que se pueden compartir.
2. Revisa el [frente de la calle](docs/catastro/README.md) y el [inventario de locales](docs/comercios/COMERCIOS.md). Calcula `npm run alturas -- data/dossiers/calle-ancha --plan`. Consigue los LAZ autorizados antes de medir. Abre el perfil de cada pieza singular por separado.
3. Repite las cámaras de [Catedral](examples/catedral/README.md) o [Cabot](examples/calle-ancha/README.md) con `tools/zones/render.py`. Usa `npm run comparar` para revisar la primera pasada, registra discrepancias y repite tras corregir. Guarda cada versión antes de reutilizar el nombre.
4. Ejecuta `npm run auditar -- examples/catedral/zona.json` o pasa el escenario correspondiente. Identifica los solapes que requieren examen y comprueba el paso a pie si dispones del juego. Completa [la entrega](docs/agentes/ENTREGA.md) con lo probado y lo pendiente.

## Guardar y recuperar una toma

Con escritorio y Chromium instalado mediante `npx playwright install chromium`, ejecuta el capturador en una terminal interactiva. Mantén la sesión abierta mientras encuadras. Puedes sustituir la búsqueda por la URL larga de Maps entre comillas.

```bash
npm start -- --zona feria "Puerta de Hierros, Recinto Ferial, Albacete"
```

Entra en la panorámica, espera a que termine el giro y envía **una orden por línea** a la misma terminal. Espera la ruta JSON antes de mover el visor otra vez. Si el agente solo tiene acceso a la terminal y la cámara ya está guardada, trabaja con esa ficha.

- `vista` crea solo el JSON. Comprueba que `image` e `interfaceHidden` valen `null`.
- `limpia` crea PNG, JSON y HTML. Lee `interfaceHidden` para saber si se ocultaron los controles. Si vale `false`, revisa la imagen antes de repetir la toma.
- `interfaz` crea los tres archivos y mantiene los controles. Intro en blanco equivale a `limpia`, salvo si arrancaste con `--con-interfaz`.
- `salir` cierra la sesión. Si aparece el aviso de cookies, `rechazar` intenta pulsar «Rechazar todo».

Las tomas de este ejemplo están en `data/raw/zones/feria/street-view/`. Conserva juntos los archivos con el mismo identificador. El HTML compara la imagen con un visor que entienda `?vista=`. Para Open City pasa el JSON al adaptador.

Si falta la ficha, comprueba la URL con [panoramaPose](tools/street-view-pose.mjs). El lector necesita una panorámica resuelta y estable. Si devuelve `null`, evita rellenar los campos con la posición de búsqueda. Un rumbo omitido solo se interpreta como norte si la URL lo confirma. Si el navegador no está disponible, los ejemplos incluidos permiten probar el resto del flujo.

### Leer una URL sin escritorio

Si recibes una URL larga y solo necesitas la cámara, puedes llamar al lector directamente. En Bash, sustituye la URL sintética de la prueba por la que recibiste. Las comillas simples conservan los signos de exclamación y otros caracteres de la URL.

```bash
node --input-type=module - 'https://www.google.com/maps/@39.0028268,-1.8656284,678a,80y,233h,94t/data=!3m7!1e1!3m5!1sejemplo!2e0' <<'JS'
import { panoramaPose } from './tools/street-view-pose.mjs';
const pose = panoramaPose(process.argv[2]);
if (!pose) throw Error('Falta una panorámica resuelta');
console.log(JSON.stringify(pose, null, 2));
JS
```

La prueba devuelve rumbo 233°, inclinación 4° y campo vertical 80°. Esta lectura local no abre la web ni crea archivos. Para proyectar el resultado con Open City añade `heightAboveGround` en metros y `viewport` con `width` y `height` en píxeles. Usa los valores de la toma o identifica las estimaciones. Consulta la [ficha del paseo](examples/feria/paseo.json).

## Reproducir el Templete

Este primer comando funciona sin navegador, Blender ni Rust. Solo calcula la cámara.

```bash
npm run open-city -- examples/feria/templete.json examples/feria examples/feria/anclaje.json
```

Espera `OC_CAM='-50,1.7,130;-50.76419,2.90088,120.10182'` y `OC_BENCH_RES=1440x810`. El primer punto es el ojo y el segundo está 10 m por delante en la dirección de la mirada. El Templete se encuentra en el distrito oeste. El aviso de terreno plano es esperado en Feria.

Para obtener el PNG con [Open City preparado](https://github.com/NicoRuedaA/open-city/blob/main/docs/ENTORNO_DESARROLLO.md) en la carpeta contigua, ejecuta lo siguiente.

```bash
npm run feria -- ../open-city templete
```

El lanzador indica dónde está la ciudad externa mediante `OC_CIUDADES`, fija las 16 h y espera 480 fotogramas. Usa `--dev` para compilar en desarrollo o define `OPEN_CITY_BIN` con la ruta del ejecutable existente. Si la captura sale negra, comprueba la [configuración de arranque](README.md#probar-en-open-city) y los errores de carga de recursos.

Abre el archivo que acaba de imprimir la terminal. Contrasta la cúpula, el contacto de la balaustrada con el suelo y la posición de los árboles con la [vista de referencia](docs/feria/open-city-templete.webp). Para revisar el conjunto usa `recinto` o `redondeles`. Para la calle usa `paseo` o `juego`. Sin nombre de vista se usa `recinto`.

## Adaptar otra zona o ciudad

1. Guarda una frontal, una oblicua y una llegada a unos diez metros. Repite las tres con la misma resolución y altura tras cada cambio de geometría.
2. Usa `lat` y `lon` en WGS84. El rumbo crece en sentido horario desde el norte y la inclinación es positiva hacia arriba. La altura de captura predeterminada es 2,5 m. Las cámaras a pie de Feria usan 1,70 m. `OC_CAM` controla la dirección y deja la óptica en manos del juego.
3. Los campos `x`, `z` y `game` del capturador corresponden al mapa de Albacete. Para Murcia y Santander usa los perfiles de [open-city.mjs](open-city.mjs). Para otra ciudad aporta un [anclaje](examples/feria/anclaje.json) con la misma proyección que el mapa. Verifica un segundo punto alejado.
4. Sustituye en la orden de exportación la ficha, la carpeta que contiene `city.toml` y, si procede, el anclaje. Si existe `relief.toml`, el adaptador suma la cota a la altura del ojo. Una cámara fuera del mapa exige revisar la proyección, el distrito y los límites del relieve.
5. Para una ciudad instalada en `ciudades/`, ejecuta la orden impresa desde la raíz de Open City. Para una ciudad externa, añade `OC_CIUDADES` con la ruta absoluta de la carpeta que contiene la ciudad. El nombre de la subcarpeta debe coincidir con `OC_CIUDAD`.

## Medir antes de modelar

1. Revisa la [guía de LiDAR](docs/lidar/README.md). Con [uv](https://docs.astral.sh/uv/getting-started/installation/) instalado, usa `npm run lidar -- --plan` para la [puerta](examples/feria/lidar/puerta.json). En otro encargo pasa la ficha del objeto tras `--` en cada orden. Comprueba pivote, huella por cuerpo, giro y huso. Conserva una copia de los resultados anteriores.
2. Para una descarga automática de prueba usa `npm run lidar -- --indice examples/feria/lidar/indice.json`. Si ya tienes el repositorio puedes medir sin descargar con `npm run lidar -- --muestra`. Estos recortes solo cubren la puerta.
3. Para otra pieza usa la caché de la campaña con `--cache`. Descarga los bloques que falten con `--indice` si hay enlaces HTTPS autorizados. Con escritorio y Chromium, `--catalogo` localiza las fichas y `--cnig` intenta descargar desde el portal. Si el CNIG solicita intervención o responde 403, entrega las fichas y las claves de los LAZ pendientes. Continúa con el material disponible e identifica qué falta por medir.
4. Abre `perfil.png` y lee `medidas.json` en `data/lidar/<id>/`. Registra año, clasificación, CRS, suelo, conteos y dispersión por cuerpo. Con menos de 20 puntos de cubierta deja la altura pendiente. Contrasta el perfil con fotos y ortofoto antes de fijar alero, cumbrera y remates.
5. [Carga los puntos en una copia de Blender](docs/lidar/README.md#4-contrasta-la-malla-en-blender). Compara de frente y de lado. Exporta la geometría limpia, conserva las referencias en `data/` y atribuye los derivados. Entrega la decisión tomada por pieza junto a las capturas emparejadas.

## Modificar y validar el modelo

[puerta.py](examples/feria/puerta.py) carga el [GLB R6](examples/feria/models/puerta.glb) con `--r6`. Sin esa opción construye la puerta simplificada. Usa `frontal` y repite con `oblicua`. Las fichas aéreas del recinto exceden el límite de altura de este script.

```bash
blender -b --factory-startup --python-exit-code 1 -P examples/feria/puerta.py -- examples/feria/frontal.json --r6
```

Busca `5 pasos · 45 rayos libres en la malla`. Revisa `puerta.blend` y `vista.png` en `data/feria/frontal/r6/`. El ejercicio sin `--r6` deja también un GLB en `data/feria/frontal/`. Otra ejecución con la misma ficha reutiliza esos nombres. Para probar una revisión en el juego, sustituye el GLB de la puerta en una copia del escenario o en la rama de trabajo y conserva la versión previa.

Los dos distritos comparten coordenadas en metros, con X al este, Z al sur e Y hacia arriba. La puerta está en `[128, 128]` y el Templete en `[-52.1, 102.8]`. Revisa las colocaciones de [este](examples/feria/scenery/d0_0.toml) y [oeste](examples/feria/scenery/d-1_0.toml). Las cajas `solid` se editan por separado. Las de la puerta siguen los ejes locales de la malla y las de `suelo.glb` agrupan muros y apoyos del recinto.

Para validar el escenario desde City Reconstruction con ambos proyectos contiguos, ejecuta en Bash o equivalente.

```bash
(cd ../open-city && cargo run -p city_tools -- validate ../city-reconstruction/examples/feria)
```

## Verificación y entrega

- Ejecuta `npm test`. Para los dossiers, lotes y comparativas añade `npm run test:zonas`. Para LiDAR añade `npm run test:lidar` y contrasta la muestra con la tabla de la guía. Para aislar un cambio usa `node --test tests/camera.test.mjs`, `node --test tests/open-city.test.mjs` o `node --test tests/feria.test.mjs`. Usa datos sintéticos en las pruebas.
- Si cambias la geometría, revisa la misma cámara antes y después y recorre el paso afectado en ambos sentidos cuando sea posible. Los rayos de Blender prueban la malla y las pruebas de Node revisan las cajas. Indica por separado si comprobaste el recorrido en el juego.
- Entrega las rutas de los resultados, la cámara utilizada, los comandos que funcionaron y las limitaciones observadas. Si solo calculaste la cámara, identifica la imagen de referencia como tal.
