# City Reconstruction

**Del vuelo LiDAR a una ciudad que puedes recorrer.** Explora la Feria de Albacete en 3D, mide sus cubiertas y atraviesa la Puerta de Hierros en [Open City](https://github.com/NicoRuedaA/open-city). Aquí compartimos las herramientas, los modelos y el método de *Albacete · mundo abierto*.

[![Los 416.359 puntos del vuelo LiDAR dejan paso al modelo 3D del Recinto Ferial, con los Redondeles a la izquierda y la Puerta de Hierros a la derecha](docs/feria/recinto-lidar.webp)](#instalar)

*Los mismos 320 × 210 m, vistos desde la misma cámara. El láser dibuja hasta las copas del paseo. La reconstrucción permite distinguir la Capilla, los soportales y el Templete. [Cómo se hizo](docs/lidar/README.md#explorar-el-recinto-en-3d) · [LiDAR-PNOA 2025 y créditos](examples/feria/lidar/README.md).*

[**Abrir el visor**](#instalar) · [Medir un tejado](#medir-con-lidar) · [Modelar en Blender](#modelar-en-blender) · [Entrar en el juego](#probar-en-open-city) · [Reconstruir otra zona](METODO.md) · [Trabajar con agentes](AGENTS.md)

## Puerta de Hierros

| El vuelo de 2025 sobre la malla | La entrada en Open City |
| --- | --- |
| [![Puntos LiDAR sobre las tres cubiertas y el frontón de la R6](docs/lidar/puerta-r6.webp)](docs/lidar/README.md) | [![Entrada detallada con el escudo, los cinco pasos y la Capilla al fondo](docs/feria/open-city-r6.webp)](#probar-en-open-city) |

Desde el aire se distinguen los tres tejados. A pie de calle se ven también **dos pasos estrechos entre los tres arcos**. Para reconstruirlos combinamos la nube de puntos con fotos tomadas desde ambos lados. Puedes abrir el mismo modelo detallado **R6** en el visor, en Blender y en el juego.

**Descarga directa** · [Puerta R6 en GLB](https://raw.githubusercontent.com/rubmoyanop/city-reconstruction/main/examples/feria/models/puerta.glb) · [Nube del recinto en PLY](https://raw.githubusercontent.com/rubmoyanop/city-reconstruction/main/examples/feria/lidar/feria.ply) · [Dos recortes LAZ](examples/feria/lidar/) · [Escenario completo](examples/feria/)

## Instalar

Con Git y Node.js 22.18 o posterior, genera el visor desde la carpeta del proyecto.

```bash
git clone https://github.com/rubmoyanop/city-reconstruction.git
cd city-reconstruction
npm ci
npm run visor
```

Abre **`data/visor/feria.html`** en un navegador con WebGL 2. El HTML lleva los datos y las mallas dentro. Una vez generado, funciona sin conexión, sin servidor y sin instalar Blender.

1. En **Recinto**, arrastra para girar y mueve el deslizador de LiDAR a Modelo 3D. Sigue los dos anillos de la plaza hasta el paseo.
2. En **Planta**, acerca la Capilla con la rueda o pellizca en una pantalla táctil. Busca las líneas de árboles que flanquean el paseo.
3. En **Puerta**, pulsa **Superponer**. En **Alzado**, baja la intensidad de los puntos hasta que veas el tejado detrás del frontón. [Comprueba su altura](#medir-con-lidar).

## Tres ejercicios de reconstrucción

| [Feria](docs/feria/README.md) | [Catedral](examples/catedral/README.md) | [Calle Ancha](examples/calle-ancha/README.md) |
| --- | --- | --- |
| ![La Sartén desde el sur](docs/feria/open-city-recinto.webp) | ![Escalinata y torre](docs/casos/catedral-conjunto.webp) | ![Miradores de Casa Cabot](docs/casos/calle-ancha-esquina.webp) |
| Recorre dos distritos desde la puerta hasta el Templete. | Resuelve un desnivel de 4,71 m y ajusta una cámara a la foto. | Sigue la alineación de los miradores y sitúa los comercios por fachada. |

La Feria incluye una ciudad para Open City. La Catedral y Casa Cabot son estudios de Blender con mallas de cerca y de lejos. Los tres se pueden explorar con los archivos del repositorio.

### Del terreno a la fachada

1. **Investiga.** [Prepara un dossier](docs/investigacion/README.md), identifica las [partes y el frente de calle](docs/catastro/README.md) y [mide las cubiertas](docs/lidar/README.md).
2. **Modela.** [Ajusta la cámara](docs/fotogrametria/README.md), [construye el volumen](docs/arquitectura/README.md), [documenta los locales](docs/comercios/README.md) y [contrasta los materiales](docs/materiales/README.md).
3. **Comprueba.** [Compara dos niveles de detalle](docs/optimizacion/README.md), [prueba las colisiones](docs/validacion/README.md) y [organiza la segunda revisión](docs/agentes/README.md).

### Herramientas opcionales

| Qué quieres hacer | Qué necesitas |
| --- | --- |
| Comparar las imágenes | Abre [docs/feria/comparar.html](docs/feria/comparar.html) desde la carpeta descargada. Funciona sin servidor. En GitHub verás el código. |
| Usar el script de Maps | Ejecuta `npx playwright install chromium` una vez. Necesitas un escritorio. |
| Medir las cubiertas | [uv](https://docs.astral.sh/uv/getting-started/installation/) y los [dos recortes LiDAR incluidos](examples/feria/lidar/). |
| Construir la puerta | Blender en el PATH. El ejercicio se ha probado con Blender 5.3.1. |
| Verla en el juego | Una copia de Open City con sus dependencias. Los [13 GLB](examples/feria/models/) ya están incluidos. |

Las fichas de ejemplo para [Blender](#modelar-en-blender) y [Open City](#probar-en-open-city) funcionan sin cuenta de Google ni clave de API.

### Prueba rápida con la Catedral

Desde la raíz, con [uv](https://docs.astral.sh/uv/getting-started/installation/) instalado para las herramientas Python, ejecuta estas dos órdenes. Abre el HTML que imprime la segunda. La primera ejecución prepara Python 3.12 y las dependencias.

```bash
npm run auditar -- examples/catedral/zona.json
npm run comparar -- docs/casos/catedral.jpg docs/casos/catedral-foto.webp
```

| Fotografía de Hetemacaba, CC0 | Vista estimada en Blender |
| --- | --- |
| ![La portada real de la Catedral](docs/casos/catedral.jpg) | ![Render de la portada](docs/casos/catedral-foto.webp) |

[Original y créditos](docs/casos/README.md). Alterna entre cortina y opacidad. Comprueba el rosetón, los faroles y el borde de la puerta. Sigue el [ejemplo de la Catedral](examples/catedral/README.md) para generar el render.

### Herramientas para cada etapa

[Guarda una cámara de calle](#guardar-una-cámara) para repetir la toma. El [método completo](METODO.md) explica cómo [adaptar el trabajo a otra ciudad](#usar-otra-ciudad).

| Orden desde la raíz | Resultado |
| --- | --- |
| `npm run dossier -- examples/calle-ancha/zona.json --fotos 2` | Consulta Catastro, IGN, OSM, Panoramax y Commons. Guarda la planta y las referencias en privado. |
| `npm run alturas -- data/dossiers/calle-ancha --plan` | Calcula las teselas del lote. Con los LAZ preparados, quita `--plan` para medir todas las partes completas. |
| `npm run alturas -- data/dossiers/calle-ancha --mds` | Mide las cubiertas con el modelo de 2,5 m del IGN, [sin descargar LAZ](docs/investigacion/README.md#sin-descargar-laz). |
| `npm run lidar -- --muestra` | Mide el ejemplo de Feria con los dos recortes incluidos. |
| `npm run auditar -- examples/feria/city.toml` | Revisa las cajas y costes de los dos distritos. |
| `npm run comparar -- docs/casos/calle-ancha-conjunto.webp docs/casos/calle-ancha-conjunto-lod1.webp` | Crea una comparación local con muestreo de color. |
| `npm run comparar -- data/antes data/despues` | Reúne en una página [todas las vistas](docs/fotogrametria/README.md#varias-vistas-a-la-vez) con el mismo nombre. |

## Leer la calle antes de modelar

| Puerta de Hierros · fotografía | Modelo de Albacete · Blender |
| --- | --- |
| ![Foto del arco central desde la plaza, con el alero y el escudo](docs/feria/foto-detalle.webp) | ![Render del mismo detalle con cámara estimada](docs/feria/modelo-detalle.webp) |

*Fotografía de [Hetemacaba, CC0](https://commons.wikimedia.org/wiki/File:Puerta_de_Hierros_de_Albacete_%2835131%29.jpg). La posición de la segunda cámara se ha estimado visualmente. [Fuentes y créditos](docs/feria/README.md).*

| Vista desde la plaza | Vista desde el recinto |
| --- | --- |
| ![El mástil tapa parte de la fachada entre los pabellones laterales](docs/feria/foto-plaza.webp) | ![Desde el interior se aprecian el fondo del arco y las columnas de los pasos laterales](docs/feria/foto-interior.webp) |

*Fotos de Hetemacaba, CC0. [Plaza](https://commons.wikimedia.org/wiki/File:Puerta_de_Hierros_de_Albacete_%2813989%29.jpg) e [interior](https://commons.wikimedia.org/wiki/File:Puerta_de_Hierros.jpg).*

1. **Desde la plaza**, sigue los tres tejados. El mástil cruza el centro del frontón en la imagen, pero está delante. Si lo unes a la cubierta, la vista oblicua delatará el error.
2. **Desde dentro**, mira a ambos lados del arco. Las uniones bajas tienen columnas. Entre ellas hay que dejar sitio para pasar.
3. **A pie de arco**, identifica qué sobresale y qué está retranqueado. Las dovelas forman el borde, el túnel continúa detrás y las rejas están recogidas. Separa las luces temporales de Feria de la estructura permanente.

Para situar las piezas usamos la planta de Catastro, ortofoto PNOA, terreno y LiDAR. Las fotos ayudan a interpretar esos datos. En el [método de trabajo](METODO.md) explico cómo separar lo medido, lo observado y lo estimado.

## Guardar una cámara

```bash
npm start -- --zona feria "Puerta de Hierros, Recinto Ferial, Albacete"
```

1. Abre una panorámica en el navegador. Comprueba que estás en el acceso al recinto. En los Jardinillos hay otra puerta.
2. Encuadra el arco, suelta el ratón y espera a que se estabilice la dirección del navegador.
3. Vuelve a la terminal y elige qué guardar. Puedes hacer varias tomas sin cerrar el navegador.

| Quiero guardar… | Escribo y pulso Intro | Archivos |
| --- | --- | --- |
| Solo la cámara y el enlace a la panorámica | `vista` | JSON |
| La imagen y la cámara, intentando ocultar los controles | `limpia` o **Intro en blanco** | PNG, JSON y HTML |
| La imagen con los controles visibles y la cámara | `interfaz` | PNG, JSON y HTML |

Cada toma queda en `data/raw/zones/feria/street-view/`. Los archivos comparten identificador. Abre el PNG para revisar la referencia, usa el JSON para repetir la toma en el juego y abre el HTML para compararla con un visor compatible con `?vista=`. Para Open City usa [el adaptador](#probar-con-murcia).

**Ejemplo.** Pulsa Intro frente a la puerta. Muévete hasta una esquina y escribe `interfaz` para conservar también los controles de esa vista. Escribe `salir` para terminar. El [catálogo local](#referencia-del-capturador) se actualiza con cada toma.

### Una cámara que puedes repetir

Estos son los datos esenciales de [juego.json](examples/feria/juego.json). Diseñamos esta vista a 31 m del centro de la puerta para comparar Blender y Open City.

```json
{
  "lat": 38.9969274936,
  "lon": -1.8679829729,
  "heading": 277.60867,
  "pitch": 14,
  "fov": 60,
  "heightAboveGround": 1.7,
  "viewport": { "width": 1440, "height": 810 }
}
```

Mira al oeste, un poco al norte, con la cámara a 1,70 m del suelo y 14° hacia arriba. El visor tiene formato 16:9. Si cambias la altura o el campo de visión a mitad de una comparación, la misma puerta parecerá distinta.

### Qué hacer cuando el GPS y la foto discrepan

| Posición publicada · 59 m | Posición ajustada · 17 m |
| --- | --- |
| ![Desde las coordenadas de la foto se ve toda la puerta](docs/feria/modelo-gps.webp) | ![Desde el eje del arco encajan mejor el escudo y el alero](docs/feria/modelo-detalle.webp) |

La [foto de detalle](docs/feria/foto-detalle.webp) apenas deja ver los pabellones. Al situar el modelo en la [posición publicada](examples/feria/gps.json) y apuntar al centro con 51° de campo vertical, entraba el edificio entero. Acercamos la cámara al eje del arco y ajustamos el rumbo y la inclinación **sin cambiar la malla**. La [segunda ficha](examples/feria/detalle.json) aproxima el encuadre. El punto de toma exacto sigue sin verificarse.

Prueba las vistas 01 y 02 del [comparador local](docs/feria/comparar.html). Desliza la línea por la punta de la estrella, los extremos del alero y la parte alta del arco. Así se ve enseguida si una corrección mejora solo un detalle o toda la silueta.

## Medir con LiDAR

Antes de levantar los muros, comprobamos la planta con Catastro y la ortofoto. Después usamos los pulsos láser del vuelo PNOA para medir cuánto sobresale cada cuerpo del suelo. La Puerta de Hierros tiene una dificultad que pasa desapercibida en la foto. **El límite entre dos teselas pasa por el tejado central.** Si descargas solo la del centro, pierdes parte de la cubierta.

![La Puerta de Hierros cruza dos teselas LiDAR. A la derecha, coordenadas para localizarlas en el CNIG](docs/lidar/teselas.webp)

Prueba con los datos del vuelo de 2025 que acompañan al ejercicio. La primera orden localiza las teselas. La segunda mide los tres pabellones y dibuja la planta y el alzado. Funciona sin abrir Blender ni el navegador.

```bash
npm run lidar -- --plan
npm run lidar -- --muestra
```

Abre `data/lidar/puerta/perfil.png`. En el centro se ven dos grupos de puntos. El inferior dibuja el tejado y el superior sigue el frontón. En la muestra, 540 retornos interiores del cuerpo central dan una mediana de 12,97 m. El 95 % queda por debajo de 17,31 m. Usar esa cifra como cumbrera elevaría casi tres metros el tejado del ejercicio.

![Alzado de la R6 con los retornos bajos de la cubierta y el grupo rojo del frontón](docs/lidar/alzado-r6.webp)

*Vista Alzado del visor con Superponer activo. El color de los puntos indica la altura sobre el suelo local. Obra derivada de LiDAR-PNOA-cob3 2022-2025 CC-BY 4.0 [scne.es](https://www.scne.es/).*

La [guía ilustrada de LiDAR](docs/lidar/README.md) explica cómo [descargar los LAZ con un agente o a mano](docs/lidar/README.md#2-consigue-los-laz), interpretar las medidas y repetir el proceso con otro edificio. Para probar la descarga automática de los recortes sin escritorio usa `npm run lidar -- --indice examples/feria/lidar/indice.json`.

## Modelar en Blender

### Abrir la Puerta de Hierros R6

[La malla de Albacete](examples/feria/models/puerta.glb) tiene 52.679 triángulos y seis materiales. En Blender puedes importarla como glTF 2.0 o usar esta orden para situar la cámara, comprobar los cinco pasos y guardar una escena editable.

```bash
blender -b --factory-startup --python-exit-code 1 -P examples/feria/puerta.py -- examples/feria/frontal.json --r6
```

| Desde la plaza | Desde el noreste |
| --- | --- |
| ![La R6 de frente con rejas, remate y tejas](docs/feria/modelo-frontal.webp) | ![La misma puerta con la profundidad de los arcos a la vista](docs/feria/modelo-oblicua.webp) |

Abre `data/feria/frontal/r6/puerta.blend`. Para la segunda imagen cambia `frontal.json` por `oblicua.json`. El [comparador de fotografías](docs/feria/comparar.html) se abre desde la copia local. En GitHub se muestra su código.

### Construir los cinco pasos desde cero

Sin `--r6`, [puerta.py](examples/feria/puerta.py) construye una versión didáctica con volúmenes simples. Sirve para cambiar la luz de un arco y ver qué ocurre al atravesarlo. Sus archivos se guardan por separado y la escena de Open City sigue usando la R6.

```bash
blender -b --factory-startup --python-exit-code 1 -P examples/feria/puerta.py -- examples/feria/frontal.json
```

<details>
<summary>Ver los volúmenes del ejercicio antes de añadir la forja, los aleros y el escudo</summary>

| Ejercicio · frontal | Ejercicio · oblicua |
| --- | --- |
| ![Volúmenes simplificados con tres arcos y dos pasos menores](docs/feria/ejercicio-frontal.webp) | ![La oblicua deja ver el espesor de los muros y los túneles](docs/feria/ejercicio-oblicua.webp) |

</details>

### Qué hace el script

1. **Sitúa la cámara.** Convierte latitud y longitud a metros, resta el centro del edificio y deshace su giro de 1,438 radianes. En Blender la altura pasa a Z.
2. **Levanta los tres cuerpos.** En `construir()` el pabellón central mide 12,40 m de frente. El alero queda a 11,68 m y la cubierta llega a 14,45 m. Los dos pabellones laterales terminan a 10,25 y 10,20 m.
3. **Abre los túneles.** En `pabellon()` el contorno sube por una jamba, recorre el semicírculo en 24 tramos y baja por la otra. Al extruir ese perfil el arco queda abierto en toda su profundidad.
4. **Añade el relieve.** Las dovelas sobresalen del muro. Los pilares dejan dos pasos estrechos bajo las cubiertas bajas. El frontón llega a 18,03 m y la aguja continúa por encima.
5. **Comprueba el paso.** `verificar()` lanza nueve rayos por abertura, a tres alturas y tres posiciones laterales. El resultado esperado es `5 pasos · 45 rayos libres en la malla`. Las colisiones del motor se definen aparte.

La versión didáctica deja `puerta.blend`, `puerta.glb` y `vista.png` en `data/feria/<nombre-de-la-ficha>/`. Abre el .blend para editar las piezas. Para usar tu propia cámara de la puerta, sustituye el último argumento por la ruta que imprimió `vista`. El script supone suelo plano y admite cámaras entre 1 y 200 m del centro.

**Revisa la cubierta con los puntos reales.** Si has hecho la medición, [añade la nube a una copia del modelo](docs/lidar/README.md#4-contrasta-la-malla-en-blender). Comprueba de frente y de lado dónde cambia la pendiente. Para los huecos de los arcos vuelve a las fotos de la plaza y del interior.

**Prueba una modificación.** En `construir()` cambia el radio del arco central de `3.1` a `2.0`. La prueba falla porque deja de caber el paso libre de 4,52 m. Recupera el radio inicial y vuelve a generar la malla. El [GLB R6 del juego](examples/feria/models/puerta.glb) se mantiene separado de las pruebas locales.

## Probar en Open City

La puerta da acceso al paseo. Al fondo está la Capilla y, al cruzarla, aparece la plaza del Templete. Desde arriba se entiende por qué los pabellones y los anillos del recinto se conocen como **la Sartén**.

![Los Redondeles, con la Capilla en primer plano y el Templete en el centro](docs/feria/open-city-redondeles.webp)

| Paseo hacia la Capilla | Plaza del Templete |
| --- | --- |
| ![Adoquines y dos filas de árboles entre los pabellones](docs/feria/open-city-paseo.webp) | ![Templete y balaustrada desde el sur de la plaza](docs/feria/open-city-templete.webp) |

Prepara [Open City con Rust, Git LFS y sus recursos](https://github.com/NicoRuedaA/open-city/blob/main/docs/ENTORNO_DESARROLLO.md) junto a `city-reconstruction`. Desde **City Reconstruction**, elige una toma. La primera orden reproduce la vista aérea de los dos distritos y la última sitúa la cámara delante del arco.

```bash
npm run feria -- ../open-city
npm run feria -- ../open-city redondeles
npm run feria -- ../open-city paseo
npm run feria -- ../open-city templete
npm run feria -- ../open-city juego
```

El [lanzador](examples/feria/captura.mjs) carga la ciudad externa con `OC_CIUDADES`, oculta la interfaz y guarda un PNG en `data/feria/<vista>/`. El juego se cierra al terminar. La primera compilación puede tardar varios minutos. Añade `--dev` para compilar en desarrollo. Si ya tienes un ejecutable compatible, define `OPEN_CITY_BIN` con su ruta para saltarte la compilación.

### Cómo encajan los dos distritos

1. **Conserva el anclaje.** La puerta está en `[128, 128]` en el [distrito este](examples/feria/scenery/d0_0.toml). El Templete queda 180,1 m al oeste y 25,2 m al norte. Su posición `[-52.1, 102.8]` pertenece al [distrito oeste](examples/feria/scenery/d-1_0.toml). Open City usa coordenadas de ciudad también al cruzar el límite X = 0.
2. **Continúa el suelo bajo los arcos.** Para el [suelo](examples/feria/models/suelo.glb) unimos 22 superficies de la plaza, los paseos, los anillos y los pasos. Recortamos las intersecciones antes de triangular para evitar que dos caras a la misma altura parpadeen. La textura del adoquín se repite cada 1,20 m y conserva el eje de la puerta.
3. **Comprueba la línea de visión.** Desde [juego](examples/feria/juego.json) se ve la Capilla por el arco central. Desde [paseo](examples/feria/paseo.json) comprueba que las dos filas de árboles dejan libre el acceso. Desde [templete](examples/feria/templete.json) mira si la balaustrada se apoya en el suelo.

### Validar y entrar a pie

Desde la raíz de **Open City**, en Bash, ejecuta lo siguiente.

```bash
cargo run -p city_tools -- validate ../city-reconstruction/examples/feria
OC_CIUDADES="$PWD/../city-reconstruction/examples" OC_CIUDAD=feria OC_TURISTA=1 cargo run --release -p city_app
```

Atraviesa el arco central, sigue el paseo y cruza la Capilla. Rodea el Templete y vuelve por los soportales. Para empezar dentro de los Redondeles, añade `OC_START="-50.8,75.2"` antes de `cargo run` en la segunda orden.

El [archivo de escenario](examples/feria/scenery/d0_0.toml) coloca el GLB en `[128, 128]` con `yaw_deg = 82.39133`. Las cajas `solid` de la puerta describen pilares y dinteles. Las del suelo agrupan el resto de los muros y apoyos en coordenadas de ciudad. Si cambias los huecos en Blender, actualiza esas cajas y repite el recorrido.

### Mismo motor, otra malla

<details>
<summary>Comparar la primera versión con la R6 desde el mismo punto</summary>

| Puerta del ejercicio | Puerta detallada de Albacete |
| --- | --- |
| ![La Capilla a través del arco de la puerta del ejercicio](docs/feria/open-city-demo.webp) | ![La misma vista de la puerta con detalles de forja y piedra](docs/feria/open-city-r6.webp) |

La primera captura conserva el ejercicio simplificado. La segunda usa **el modelo R6 que carga ahora el distrito**. Se mantienen cámara, hora, luz y resolución. Mira el espesor del alero, la sombra de las dovelas y las rejas plegadas. La vista 08 del [comparador](docs/feria/comparar.html) alterna ambas capturas. La 07 enfrenta el ejercicio de Blender con el mismo GLB en el juego.

</details>

**Alcance de la prueba.** Validamos los dos distritos y capturamos ambas versiones en [Open City 9575138](https://github.com/NicoRuedaA/open-city/tree/9575138fadc33d7eaa45f32bb7e0410a66def843), Linux, Vulkan y perfil de desarrollo. La prueba automática comprueba el paso entre la plaza y el Templete contra las cajas del escenario. Queda por comprobar a pie cada colisión. El suelo es plano y las manzanas del fondo son decorado simplificado. [Procedencia, conversiones y licencias](docs/feria/README.md).

<details>
<summary>Si el juego se cierra al arrancar o la captura sale negra</summary>

En el equipo de prueba la compilación sin optimizar necesitó más pila y tiempo para cargar los materiales. El lanzador configura 64 MiB de pila por defecto para los hilos de Rust y espera hasta el fotograma 480. En Linux con X11 disponible, la siguiente variante funcionó en el equipo de prueba.

```bash
(ulimit -s 65536 && env -u WAYLAND_DISPLAY npm run feria -- ../open-city --dev)
```

Comprueba que Git LFS haya descargado los recursos y que la consola indique `ciudad: Feria`. Si ves el fondo pero falta el modelo, verifica la presencia de `examples/feria/models/puerta.glb`.

</details>

## Referencia del capturador

El [lanzador](start.cjs) localiza Chromium y ejecuta el [script original](tools/street-view.cjs). Puedes indicar otra instalación con `CHROME_EXECUTABLE`. Para que **Intro guarde la interfaz** desde el principio usa esta variante.

```bash
npm start -- --con-interfaz --zona feria "Recinto Ferial de Albacete"
```

- Las órdenes [`vista`, `limpia` e `interfaz`](#guardar-una-cámara) se escriben en la terminal y tienen prioridad sobre la opción de arranque. `rechazar` intenta pulsar «Rechazar todo» en el aviso de cookies. `salir` cierra el navegador.
- Si `limpia` conserva los controles, consulta `interfaceHidden` en la ficha. El script los oculta cuando reconoce el lienzo y el crédito de la panorámica. Si falta alguno, guarda la imagen con la interfaz visible.
- Con `--zona` las tomas van a `data/raw/zones/<zona>/street-view/`. Sin esa opción van a `data/raw/street-view/`. Para reconstruir el índice ejecuta `npm run referencias` y abre `data/raw/referencias-zonas.html`. La carpeta `data/` está excluida de Git.

**Si la cámara no se guarda**, entra en la panorámica y espera a que la URL deje de cambiar. El [lector](tools/street-view-pose.mjs) necesita la dirección larga de escritorio con la posición y la orientación efectivas. Una búsqueda, un enlace corto o una petición con `viewpoint` pueden llevar a otro punto. Si la URL omite el rumbo, el lector exige una confirmación explícita de que mira al norte.

## Probar con Murcia

Necesitas una copia de [Open City](https://github.com/NicoRuedaA/open-city/blob/main/docs/ENTORNO_DESARROLLO.md) junto a esta carpeta. El ejemplo funciona sin abrir Maps. Usa una [cámara de prueba](examples/belluga.json) calculada a partir del punto de inicio de Murcia.

```bash
npm run open-city -- examples/belluga.json ../open-city/ciudades/murcia
```

El adaptador lee `city.toml` y, si existe, `relief.toml`. Imprime una orden para Bash. **Copia la línea que empieza por `OC_CIUDAD=` y ejecútala desde la raíz de Open City**. El juego toma una imagen, la guarda como `vista-murcia-….png` y se cierra. Para usar tu propia cámara sustituye `examples/belluga.json` por la ruta del JSON que imprimió `vista`.

Con la [versión de referencia](https://github.com/NicoRuedaA/open-city/tree/9575138fadc33d7eaa45f32bb7e0410a66def843), el ojo queda en `[330, 1.2615, 113]` m. El suelo está a −0,4385 m y la cámara de ejemplo a 1,70 m sobre él. La orden usa las [variables de captura del juego](https://github.com/NicoRuedaA/open-city/blob/9575138fadc33d7eaa45f32bb7e0410a66def843/crates/city_app/src/main.rs#L364-L373).

- `OC_CAM` recibe posición y punto de mira. `OC_BENCH_RES` conserva la resolución del visor. El personaje conserva su inicio habitual.
- `OC_CAM` no controla el campo de visión. El juego puede mostrar más o menos fachada aunque coincidan posición y dirección. Revisa el encuadre antes de corregir geometría.
- En PowerShell define por separado las cuatro variables con `$env:NOMBRE="valor"` y después ejecuta `cargo run --release -p city_app`.
- El adaptador solo lee archivos e imprime la orden. El juego y sus recursos se instalan por separado.

## Usar otra ciudad

Hay perfiles para [Murcia](https://github.com/NicoRuedaA/open-city/blob/9575138fadc33d7eaa45f32bb7e0410a66def843/tools/ciudades/murcia/pnoa.py) y [Santander](https://github.com/NicoRuedaA/open-city/blob/9575138fadc33d7eaa45f32bb7e0410a66def843/tools/ciudades/santander/genera.py#L37-L55). En ambas se proyecta en ETRS89 / UTM 30N y se ajusta el rumbo al norte de la cuadrícula. La carpeta de la ciudad determina el perfil.

Para una ciudad nueva indica un punto con coordenadas conocidas tanto en el mundo real como en el juego. Por ejemplo, si has situado el origen de Albacete en el centro del distrito `[0, 0]`, guarda este archivo como `data/anclaje.json` tras crear la carpeta `data`.

```json
{ "lat": 38.9946, "lon": -1.8544, "x": 128, "z": 128, "projection": "local" }
```

```bash
npm run open-city -- data/camara.json ../open-city/ciudades/mi_ciudad data/anclaje.json
```

Usa tu ficha en lugar de `data/camara.json`. Elige `local` para una proyección equirectangular como la de Albacete o `EPSG:25830` si la ciudad se construyó en esa cuadrícula. Ambas suponen metros, X este y Z sur. Comprueba otro punto alejado del primero. Si hay rotación adicional, otra escala o proyección, adapta [open-city.mjs](open-city.mjs) antes de usarlo. El exportador rechaza cámaras fuera de los distritos instalados o del relieve disponible.

## Qué contiene la ficha original

- `lat`, `lon` en grados WGS84. `heading` es el rumbo desde el norte en sentido horario. `pitch` es positivo al mirar arriba. `fov` recoge el campo interpretado como vertical por el script de Albacete. `viewport` guarda ancho y alto en píxeles.
- `heightAboveGround` se estima en 2,5 m. Si conoces la altura en metros define `STREET_VIEW_HEIGHT`. `STREET_VIEW_WIDTH` y `STREET_VIEW_HEIGHT_PX` cambian el visor, de 1200 × 800 por defecto.
- `capturedAt` indica cuándo guardaste la ficha. Anota por separado la fecha que muestra la panorámica.
- **`x`, `z`, `game` y el HTML original pertenecen a Albacete.** Su origen es el Altozano. El enlace `?vista=` necesita un juego compatible, configurable con `STREET_VIEW_GAME_URL`. Open City usa las coordenadas geográficas de la ficha y vuelve a proyectarlas para cada ciudad.

## Trabajar con un agente

> Lee AGENTS.md. Prepara el visor de Feria, mide la Puerta de Hierros con la muestra incluida y genera la vista frontal R6. Explica qué parte del frontón se confundiría con la cubierta si solo usáramos el percentil 95. Comprueba los cinco pasos en la malla y en las cajas del juego. Separa lo medido de lo estimado en la [entrega](docs/agentes/ENTREGA.md).

[AGENTS.md](AGENTS.md) reúne los comandos, los archivos de salida y las comprobaciones para cada tarea. Si tienes los dos repositorios en carpetas contiguas, puedes empezar con este encargo.

> Lee AGENTS.md. Reproduce la vista del Templete en Open City con `examples/feria/templete.json`. Comprueba en la imagen si la balaustrada toca el suelo y si se ve la cúpula completa. Devuélveme el PNG y las coordenadas de la cámara. Si solo puedes exportar la ficha, dime qué falta para renderizar.

## Autor y contribuciones

**[Rubén Moyano](https://github.com/rubmoyanop)** · [Licencia MIT](LICENSE) para el código y la documentación. Consulta los [créditos y licencias de los tres casos](docs/casos/README.md) y los [créditos de los recortes LiDAR](examples/feria/lidar/README.md).

Para proponer cambios, ejecuta `npm test` y abre un PR con una prueba reproducible. Para las herramientas Python ejecuta también `npm run test:lidar` y `npm run test:zonas`. Usa datos sintéticos y evita incluir originales, direcciones privadas, perfiles de navegador o el contenido de `data/`.
