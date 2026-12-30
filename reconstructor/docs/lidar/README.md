# De la nube de puntos a la Puerta de Hierros

En la foto se ven tres arcos. Desde el aire se distinguen tres tejados y, por encima del central, otra pieza triangular. **¿Hasta dónde sube el tejado y dónde empieza el frontón?** Esta es la comprobación que hacemos entre fijar la planta y levantar el volumen en Blender.

![Los puntos del vuelo sobre la puerta detallada R6](puerta-r6.webp)

[Visor 3D](#explorar-el-recinto-en-3d) · [Ejercicio](#1-prueba-con-la-muestra) · [Descarga](#2-consigue-los-laz) · [Mediciones](#3-lee-la-nube) · [Blender](#4-contrasta-la-malla-en-blender) · [Otra pieza](#5-repite-el-proceso-con-otra-pieza) · [Encargo para un agente](#6-encargo-para-un-agente)

## Explorar el recinto en 3D

Con las [dependencias instaladas](../../README.md#instalar), ejecuta `npm run visor` y abre `data/visor/feria.html`. La primera vista corta el recinto por la mitad. A la izquierda está el vuelo de 2025 y a la derecha la escena que se monta a partir de los dos distritos del juego.

![Visor del Recinto Ferial con la nube de puntos y el modelo a la misma escala](visor.webp)

| Vista | Prueba | Qué buscar |
| --- | --- | --- |
| Recinto | Lleva el deslizador a LiDAR y después a Modelo 3D. | Los anillos rodean al Templete. Las copas visibles desde el aire ocultan parte del paseo. |
| Planta | Activa **Superponer**, acerca la Capilla y mueve el deslizador. | Comprueba que coincidan las esquinas de las cubiertas. Un desplazamiento progresivo puede indicar un giro incorrecto. |
| Puerta | Gira hasta ver la parte trasera. | El vuelo recoge bien las tejas, pero apenas entra en los túneles. Abre la [foto desde dentro](../feria/foto-interior.webp). |
| Alzado | Con **Superponer** activo deja el deslizador a la mitad. | La cubierta central y el frontón forman dos grupos de retornos. |

![Retornos sobre la R6 vista desde la plaza. Los puntos cálidos dibujan las pendientes y el frontón](alzado-r6.webp)

Los colores representan alturas relativas al suelo de la entrada, desde el azul oscuro hasta el rojo. Los árboles altos también pueden verse naranjas. En **Superponer**, los puntos se dibujan por delante de la malla, incluso los del otro lado. Gira la escena para comprobar la profundidad. **Restablecer** recupera la cámara y la cortina.

El visor toma [las colocaciones del distrito](../../examples/feria/scenery/) y deshace el giro de la puerta para que coincidan con los ejes de la nube. Carga 12 GLB en 18 posiciones. Se omite `suelo.glb`, que también incluye el decorado del entorno. Para ver pavimento, arbolado y calles usa [Open City](../../README.md#probar-en-open-city). La vista de cerca recorta 44 × 14 m alrededor de la puerta y conserva 3.760 retornos de todas las clases admitidas. La medición por pabellón aplica filtros más estrictos.

### Regenerar el archivo de puntos

La [nube PLY](../../examples/feria/lidar/feria.ply) ya viene preparada. Si quieres repetir el recorte, instala [uv](https://docs.astral.sh/uv/), ejecuta el plan y reúne los cuatro LAZ completos de la campaña CLM-ESTE 2025 según el [procedimiento del CNIG](#2-consigue-los-laz).

```bash
npm run nube -- --plan
npm run nube -- --cache data/lidar/laz
```

La segunda orden escribe `data/lidar/feria.ply`. Puedes importarlo en Blender como Stanford PLY junto al [GLB R6](../../examples/feria/models/puerta.glb). Mantén metros, Z vertical y el mismo origen. Para ver los vértices sin caras en Blender selecciona la nube y pulsa Tab y A. Los dos recortes pequeños incluidos solo abarcan la entrada. [Procedencia, límites y campos del PLY](../../examples/feria/lidar/README.md#nube-del-recinto).


## 1. Prueba con la muestra

Desde la raíz de City Reconstruction, con [Node y las dependencias instaladas](../../README.md#instalar), instala [uv](https://docs.astral.sh/uv/getting-started/installation/) y ejecuta lo siguiente.

```bash
npm run lidar -- --muestra
```

La primera ejecución prepara Python 3.12 y las [dependencias](../../tools/lidar/requirements.txt). Los dos recortes de la puerta ya vienen en el repositorio. Después puedes repetir la medición sin consultar el CNIG. Si ya tienes un entorno Python 3.12, también puedes ejecutar `python -m pip install -r tools/lidar/requirements.txt` y sustituir `npm run lidar --` por `python tools/lidar/medir.py`.

Abre `data/lidar/puerta/perfil.png`. Debes ver los tres cuerpos y dos niveles sobre el central. En la misma carpeta encontrarás `medidas.json` con las fuentes, la ficha, los conteos y las alturas, y `puntos.csv` con 6 643 puntos en metros locales. Guarda la versión anterior si quieres comparar dos pasadas con el mismo identificador.

## 2. Consigue los LAZ

El LiDAR aéreo mide distancias mediante pulsos láser. Con la posición y orientación del sensor se obtiene una nube de puntos en tres dimensiones. Un LAZ guarda esos puntos comprimidos. El [PNOA del IGN](https://pnoa.ign.es/web/portal/pnoa-lidar/productos-a-descarga) distribuye la tercera cobertura en bloques de 1 × 1 km. Para esta puerta usamos la campaña de 2025, con densidad nominal de 5 puntos/m² y clasificación automática NPC01.

### Localiza los bloques

En Albacete descargamos los originales por navegador y después trabajamos desde una carpeta local. Para repetirlo, empieza por la [ficha del objeto](../../examples/feria/lidar/puerta.json). Su centro es el pivote de la puerta. La cámara frontal está a 54 m de allí.

```bash
npm run lidar -- --plan
```

El plan calcula una envolvente con margen alrededor del objeto y devuelve las claves y los **centros de las teselas** en grados. Puede incluir una vecina de más. En el nombre `597-4318`, 597 es el este mínimo y 4318 el norte **máximo**, en kilómetros UTM. Esta tesela cubre desde 4 317 000 hasta 4 318 000 m norte.

![Vista en planta con el límite de ambas teselas sobre la puerta y las dos búsquedas por coordenadas](teselas.webp)

### Con un agente y escritorio

```bash
npx playwright install chromium
npm run lidar -- --catalogo
npm run lidar -- --cnig
```

- `--catalogo` abre Chromium, busca por coordenadas y deja una ficha `.txt` y capturas del formulario y del resultado por tesela en `data/lidar/laz/`. Es opcional.
- `--cnig` reutiliza los LAZ locales y pide los que falten, uno a uno, con el botón **Descargar** del [portal público](https://centrodedescargas.cnig.es/CentroDescargas/lidar-tercera-cobertura). Si los obtiene, valida las cabeceras, lee los ficheros completos y mide la pieza.
- **Límite observado.** Las dos búsquedas funcionaron. El portal devolvió HTTP 403 al solicitar los LAZ en la sesión automatizada. Ante una denegación, verificación o cambio de formulario, conserva los resultados y sigue por la vía manual o con enlaces autorizados. No repitas solicitudes en bucle.

### Con un agente sin escritorio

Puedes probar una descarga automática real de los dos recortes con el [índice de Feria](../../examples/feria/lidar/indice.json). Se guardan en `data/lidar/muestra/`, separados de las teselas completas.

```bash
npm run lidar -- --indice examples/feria/lidar/indice.json
```

Si tu equipo dispone de un almacén autorizado de LAZ, prepara en `data/` un JSON que asocie cada clave del plan a su **URL HTTPS directa**. Usa la estructura del índice de Feria. Una ficha HTML del CNIG no sirve como URL del fichero. Mantén privados los enlaces temporales. Para otra pieza con ficha e índice propios usarías esta orden.

```bash
npm run lidar -- data/pieza.json --indice data/enlaces.json --cache data/lidar/campana
```

El agente consulta la caché antes de descargar. Una respuesta HTML, una cabecera de otro huso o una tesela en otra posición interrumpen la operación. Separa campañas y husos en carpetas distintas. Si hay dos versiones del mismo bloque elige una antes de repetir.

### A mano desde el CNIG

1. Abre [LiDAR, tercera cobertura](https://centrodedescargas.cnig.es/CentroDescargas/lidar-tercera-cobertura). Selecciona **Coordenadas → Geográficas ETRS89**. Escribe la longitud sin signo y selecciona **O** para oeste. Pon la latitud en **N** y pulsa **Aplicar filtros**.
2. Repite con las dos filas. También puedes abrir las fichas enlazadas. Comprueba el año, el huso, la clasificación y la licencia. Pulsa el icono de descarga del LAZ.
3. Guarda los dos archivos con sus nombres originales en `data/lidar/laz/`. Vuelve a ejecutar `npm run lidar`. Para reutilizar una carpeta existente, pasa `--cache` como en el ejemplo siguiente.

| Ficha del CNIG | Longitud O | Latitud N | Campaña de referencia |
| --- | ---: | ---: | --- |
| [597-4318](https://centrodedescargas.cnig.es/CentroDescargas/detalleArchivo?sec=12805753) | 1.8740248 | 39.0010854 | CLM-ESTE 2025 · H30 · NPC01 |
| [598-4318](https://centrodedescargas.cnig.es/CentroDescargas/detalleArchivo?sec=12784865) | 1.8624784 | 39.0009734 | CLM-ESTE 2025 · H30 · NPC01 |

```bash
npm run lidar -- --cache ../albacete-mundo-abierto/data/raw/ign/lidar
```

La última orden presupone que los dos repositorios están juntos y los originales ya están en el archivo de Albacete. La medición solo lee esa carpeta. Con los dos LAZ completos y con la muestra comprobamos los mismos conteos y percentiles.

## 3. Lee la nube

![Arriba, huellas sobre la nube en planta. Abajo, alzado con suelo azul, vegetación verde y cubiertas en naranja](perfil.webp)

1. **Planta.** Superponemos la huella de cada cuerpo a los retornos del vuelo. Para un edificio nuevo cruzamos Catastro y ortofoto PNOA. Aquí los rectángulos son las dimensiones simplificadas del ejercicio. Si todos los bordes se desplazan, revisa pivote, proyección y giro antes de tocar los tejados.
2. **Suelo.** Tomamos la mediana de la clase 2 en una banda de 1 a 6 m alrededor de la unión de las huellas. En la puerta salen 2 267 puntos y una cota de 677,447 m. Restamos esa cota a cada punto para llevar el suelo a cero. La muestra conserva los milímetros de almacenamiento. La precisión de una medida depende del vuelo, la clasificación y el apoyo.
3. **Cubiertas.** Acumulamos las teselas antes de calcular percentiles. Para cada parte entramos 0,5 m desde su contorno y usamos clase 6. Las [clases 3 a 5](https://pnoa.ign.es/pnoa-lidar/procesamiento-de-los-datos) se ven en verde. Revisa los verdes entre los tejados, porque el clasificador puede confundir vegetación y arquitectura. Con menos de 20 puntos en una parte se da solo el conteo. Con menos de 20 de suelo se detiene la medición.
4. **Perfil.** Sigue la X de cada pabellón desde la planta hasta el alzado. Este agrupa todas las profundidades. Para aislar la cara de delante, filtra por una franja de Y en el CSV o revisa el lateral en Blender.

| Cuerpo | Puntos de edificio interiores | p10 | Mediana | p95 | Máximo |
| --- | ---: | ---: | ---: | ---: | ---: |
| Sur | 290 | 8,45 m | 9,07 m | 9,93 m | 10,17 m |
| Central | 540 | 11,93 m | 12,97 m | 17,31 m | 17,87 m |
| Norte | 343 | 8,46 m | 9,02 m | 9,88 m | 10,12 m |

![Puntos LiDAR en naranja sobre el modelo simplificado de los tres pabellones. El alero, la cubierta y el frontón están a distintas alturas](modelo.webp)

*Las cotas rotuladas pertenecen al [modelo didáctico](../../examples/feria/puerta.py). Los puntos naranjas proceden del vuelo de 2025. Mira el espacio que queda entre la cubierta inclinada y el triángulo superior. El [detalle fotográfico](../feria/foto-detalle.webp) permite interpretar esa separación.*

El p95 deja por debajo aproximadamente el 95 % de los puntos. Si eleváramos todo el tejado central hasta 17,31 m, quedaría **2,86 m por encima** de los 14,45 m del ejercicio. En el alzado vemos que el grupo superior pertenece al frontón. Por eso separamos alero, faldones, cumbrera y remate. Los laterales también muestran que el modelo simplifica la pendiente real. Una aguja fina puede quedar sin retornos.

## 4. Contrasta la malla en Blender

Con la muestra ya medida, carga el [modelo R6](../../README.md#modelar-en-blender) en Blender. La primera orden vuelve a escribir los resultados de la vista frontal. Conserva tus ediciones antes de repetirla.

```bash
blender -b --factory-startup --python-exit-code 1 -P examples/feria/puerta.py -- examples/feria/frontal.json --r6
blender -b data/feria/frontal/r6/puerta.blend --python-exit-code 1 -P tools/lidar/blender.py -- data/lidar/puerta
```

Abre `data/lidar/puerta/revision.blend`. La colección **LiDAR · referencia** contiene vértices sin caras, separados por clase. Selecciona **LiDAR · Edificios**, entra en modo Edición con Tab, pulsa A y encuadra la selección. Usa las vistas frontal, lateral y superior del teclado numérico (1, 3 y 7). Activa los rayos X con Alt+Z si la malla tapa los puntos.

- En la primera pasada ajusta apoyos, anchuras y cubiertas. Si usas un terreno con cotas absolutas, compara varios puntos despejados del suelo con el MDT en las mismas XY. Calcula la mediana de `cota LiDAR − cota MDT` y réstala al pasar a ese terreno. La muestra ya está referida a su suelo local. Evita descontar el desnivel dos veces. Si el desfase cambia entre esquinas, revisa la pendiente y divide el apoyo.
- En la segunda pasada contrasta el [arco](../feria/foto-detalle.webp) y el [interior](../feria/foto-interior.webp) con las fotos. La nube aérea deja huecos en muros verticales. Comprueba la luz libre, la profundidad del túnel y los dos pasos estrechos desde la calle.
- Traslada los cambios a la receta del modelo. La colección está oculta en render y la copia de revisión queda aparte. Exporta desde la escena limpia. Repite frontal, oblicua y llegada, comprueba los 45 rayos, revisa los colisionadores y [recorre la puerta en Open City](../../README.md#validar-y-entrar-a-pie).

## 5. Repite el proceso con otra pieza

Copia [puerta.json](../../examples/feria/lidar/puerta.json) a `data/pieza.json`. Cambia el identificador, el centro y las huellas antes de ejecutar `npm run lidar -- data/pieza.json --plan`.

| Campo | Qué preparar |
| --- | --- |
| `id` | Nombre distinto por variante. Se guarda en `data/lidar/<id>/`. |
| `lat`, `lon` | Pivote de la pieza en grados WGS84. En el JSON el oeste lleva signo negativo. |
| `epsg` | Proyección de los LAZ. Se admiten ETRS89 UTM 29, 30 y 31 norte, EPSG 25829, 25830 y 25831. Verifica el huso del producto en los límites. |
| `projection` | `local` para el plano equirectangular de Feria, `utm` para diferencias métricas respecto al pivote en la cuadrícula UTM. |
| `yaw` | Giro del modelo en radianes en el juego. Cero deja X al este e Y de Blender al norte. En Feria vale 1,438. |
| `parts` | Un polígono simple por cuerpo, con pares X, Y locales de Blender en metros. Separa patios, anexos y torreones en huellas sin solape. La altura local es Z. |

El [extractor](../../tools/lidar/medir.py) trabaja por bloques de 500 000 puntos. Divide conjuntos grandes en piezas con su margen a menos de 400 m del pivote. Para árboles, usa los puntos verdes sobre suelo cercano y comprueba la copa con ortofoto. Para puentes o esculturas revisa la clasificación del vuelo. El informe automático de cubiertas usa exclusivamente clase 6 y una base común. No asigna alturas a objetos sin evidencia.

## 6. Encargo para un agente

> Lee AGENTS.md y la guía de LiDAR. Usa la Puerta de Hierros. Calcula las teselas, descarga los recortes con el índice de Feria y verifica la planta y el perfil. Dime cuántos puntos respaldan cada pabellón y por qué el p95 central no fija la cumbrera. Genera la copia de Blender y contrasta el alero con la foto. Conserva el GLB original. Entrega la ficha, las fuentes, el gráfico y las discrepancias que quedan por revisar.

## Fuentes y licencia

**Obra derivada de LiDAR-PNOA-cob3 2022-2025 CC-BY 4.0 [scne.es](https://www.scne.es/)**. Datos del IGN y organismos participantes, distribuidos por el CNIG. Consulta las [condiciones de uso](https://centrodedescargas.cnig.es/CentroDescargas/politica-datos?codAgr=MOMDT&codSerie=LIDA3) y las dos fichas de 2025 enlazadas arriba.

Los [dos recortes](../../examples/feria/lidar/) cubren juntos 60 × 60 m alrededor de E 597 998,11 y N 4 317 048,77. Se conservaron 22 307 puntos de clases 2 a 6 sin marca de exclusión, con coordenadas y clase, sin color ni tiempos de vuelo. El recorte de trabajo es menor. Las capturas del visor proceden de la nube del recinto y la malla R6. Las tres láminas didácticas muestran la división por teselas, dos proyecciones de la nube y la proyección frontal de la malla de Blender sobre la que se han trazado los puntos. Recortes y láminas bajo [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Adaptación y modelo de Rubén Moyano. [Créditos de las fotos y del recinto](../feria/README.md).
