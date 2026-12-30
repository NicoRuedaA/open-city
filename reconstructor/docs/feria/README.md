# Recinto Ferial de Albacete · procedencia y cámaras

La puerta está en el acceso principal al Recinto Ferial de Albacete. Las fotos y los renders se pueden comparar sin conexión. Tras clonar el repositorio, abre [comparar.html](comparar.html) en un navegador. Arrastra la línea o usa las flechas. En GitHub el enlace muestra el código fuente del HTML.

## Del vuelo al modelo

![La nube del IGN y la reconstrucción desde una sola cámara](recinto-lidar.webp)

La animación recorre la cortina del [visor 3D](../lidar/README.md#explorar-el-recinto-en-3d). Compara [416.359 puntos](../../examples/feria/lidar/README.md#nube-del-recinto) de LiDAR-PNOA-cob3 2022–2025 con la arquitectura de los dos distritos. Capturas, animación y modelo de Rubén Moyano, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). [Fuentes de la nube](../../examples/feria/lidar/README.md).

| Puerta de Hierros R6 en Blender | Entrada en el juego |
| --- | --- |
| ![Fachada principal de la R6](modelo-frontal.webp) | ![Escudo y rejas de la entrada de Feria en Open City](open-city-r6.webp) |

[Descargar la puerta en GLB](../../examples/feria/models/puerta.glb) · [Repetir la vista en Blender](../../README.md#modelar-en-blender) · [Recorrer el conjunto](../../README.md#probar-en-open-city)

## Fotografías

Hetemacaba tomó las tres fotos el 11 de septiembre de 2026. Se descargaron de Wikimedia Commons, con licencia [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). Se han reducido a 1360 × 1024 y convertido a WebP, sin recortar ni corregir la perspectiva.

| Archivo | Original | Qué permite comprobar |
| --- | --- | --- |
| [foto-plaza.webp](foto-plaza.webp) | [Puerta de Hierros de Albacete (13989)](https://commons.wikimedia.org/wiki/File:Puerta_de_Hierros_de_Albacete_%2813989%29.jpg) | Las tres cubiertas y el mástil que oculta el centro |
| [foto-detalle.webp](foto-detalle.webp) | [Puerta de Hierros de Albacete (35131)](https://commons.wikimedia.org/wiki/File:Puerta_de_Hierros_de_Albacete_%2835131%29.jpg) | El arco, el alero y el frontón |
| [foto-interior.webp](foto-interior.webp) | [Puerta de Hierros](https://commons.wikimedia.org/wiki/File:Puerta_de_Hierros.jpg) | La cara interior, los apoyos y la profundidad del túnel |

## Qué se ha renderizado

Los archivos `ejercicio-*.webp` proceden de [puerta.py](../../examples/feria/puerta.py). Los archivos `modelo-*.webp` son renders de estudio del modelo detallado de **Albacete · mundo abierto**, revisión R6, aislado de la ciudad y con suelo plano. Ambos se hicieron en Blender 5.3.1 con Cycles. Usa la opción `--r6` para renderizar el GLB distribuido. Sin ella se construye el ejercicio simplificado, que permite estudiar las aberturas sin descargar texturas.

El modelo de Albacete usa seis materiales y 52 679 triángulos en su versión de cerca. El nivel lejano tiene 4 455. El escudo pétreo se interpretó a partir de [Albacete Escudo oficial](https://commons.wikimedia.org/wiki/File:Albacete_Escudo_oficial.png), Ignacio Gavira, dominio público según Commons. Los renders muestran el trabajo de modelado, con iluminación y entorno distintos de los de la foto.

- Geometría y cámaras de trabajo adaptadas del proyecto Albacete · mundo abierto, Rubén Moyano. Las aportaciones propias a la ciudad de ejemplo y sus renders se ofrecen con [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Código bajo [MIT](../../LICENSE).
- La huella del recinto corresponde a la parcela 7973001WJ9177D de la [Dirección General del Catastro](https://www.sedecatastro.gob.es/), partes 6 a 10. Se utilizan dimensiones simplificadas del proyecto.
- Referencias geográficas del proyecto original, ortofoto PNOA-MA, relieve y PNOA-LiDAR del [IGN/CNIG](https://www.scne.es/) con atribución CC BY 4.0 y [© colaboradores de OpenStreetMap](https://www.openstreetmap.org/copyright) bajo ODbL. Las alturas de los árboles, el acabado de los edificios de fondo y los materiales del pavimento son aproximaciones.

## El recinto y sus dos distritos

Los [modelos](../../examples/feria/models/) del recinto proceden de *Albacete · mundo abierto*, de Rubén Moyano. Se adaptaron para el ejercicio con texturas PNG y geometría sin compresión meshopt. La Capilla, los pabellones, los anillos, los soportales, los siete portales, la Cuchillería, la valla, el Templete, el mástil y la estrella se colocan por separado. El script de Blender genera únicamente la puerta didáctica.

- El conjunto se apoya en las 18 partes de la parcela 7973001WJ9177D del Catastro y en medidas del IGN/CNIG. Se ha simplificado la topografía a un plano. Los edificios de fondo son volúmenes de referencia con ventanas ilustrativas, sin interiores ni colisiones.
- El trazado de plazas y calles, los árboles, las farolas y los bancos proceden de [© colaboradores de OpenStreetMap](https://www.openstreetmap.org/copyright). Los datos derivados de OSM conservan la [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Los dos tramos de servicio del extremo norte permiten cargar los distritos peatonales en el juego y son ficticios.
- Adoquín en espiga, adoquín gris y losa de granito de Rubén Moyano. Las texturas de asfalto y césped se han reducido y convertido a PNG a partir de [Asphalt 02 de Rob Tuytel](https://polyhaven.com/a/asphalt_02) y [Leafy Grass de Charlotte Baglioni](https://polyhaven.com/a/leafy_grass), ambas [CC0 de Poly Haven](https://polyhaven.com/license).

| Cámara | Altura | Qué se ve |
| --- | ---: | --- |
| [recinto](../../examples/feria/recinto.json) | 146 m | [La Sartén completa desde el sur](open-city-recinto.webp) |
| [redondeles](../../examples/feria/redondeles.json) | 91 m | [Anillos y plaza interior](open-city-redondeles.webp) |
| [paseo](../../examples/feria/paseo.json) | 1,70 m | [Filas de árboles y Capilla](open-city-paseo.webp) |
| [templete](../../examples/feria/templete.json) | 1,70 m | [Plaza y balaustrada](open-city-templete.webp) |

## Capturas de Open City

[Ejercicio](open-city-demo.webp) y [versión detallada](open-city-r6.webp) se capturaron en [Open City, de NicoRuedaA y colaboradores](https://github.com/NicoRuedaA/open-city/tree/9575138fadc33d7eaa45f32bb7e0410a66def843). Mismo entorno, cámara, 16 h, tiempo seco y calidad alta. Para la serie se usaron capturas por tiempo y por fotograma. Consulta sus [créditos](https://github.com/NicoRuedaA/open-city/blob/9575138fadc33d7eaa45f32bb7e0410a66def843/CREDITS.md) y [fuentes y licencias](https://github.com/NicoRuedaA/open-city/blob/9575138fadc33d7eaa45f32bb7e0410a66def843/docs/FUENTES_Y_LICENCIAS.md) para el entorno. Los recursos de terceros conservan sus licencias.

La escena pública carga la **Puerta de Hierros R6 del 15 de diciembre de 2026**. Se descomprimió meshopt, se deshizo la cuantización, se recalcularon tangentes y se convirtieron las texturas WebP a PNG. La geometría coincide con la de Albacete al comparar los vértices de cada triángulo al milímetro. Las capturas `open-city-r6` y `open-city-recinto` se repitieron con el GLB publicado. `open-city-demo` conserva la comparación histórica con el ejercicio.

## Cómo leer las diferencias

Las seis cámaras de la puerta usan 1,70 m sobre el suelo como **estimación**. Las distancias se miden en horizontal hasta el centro de la puerta, situado en X −1205,9 y Z −263,2 en Albacete. La posición del centro equivale a X 128 y Z 128 en el ejemplo de Open City.

| Ficha | Distancia | Uso |
| --- | ---: | --- |
| [plaza](../../examples/feria/plaza.json) | 70,78 m | Posición publicada para la foto 13989. Estimación de rumbo, inclinación y óptica |
| [gps](../../examples/feria/gps.json) | 59,24 m | Posición publicada para la foto 35131, apuntando al centro del conjunto |
| [detalle](../../examples/feria/detalle.json) | 17,20 m | Posición estimada sobre el eje a partir del encuadre de la misma foto |
| [juego](../../examples/feria/juego.json) | 31,00 m | Comparación con campo vertical de 60° en Blender y Open City |
| [frontal](../../examples/feria/frontal.json) | 54,07 m | Cámara de trabajo para comparar los tres cuerpos |
| [oblicua](../../examples/feria/oblicua.json) | 47,49 m | Cámara de trabajo para revisar el fondo y los aleros |

En la foto 35131, el arco y el alero ocupan casi todo el cuadro. La posición publicada deja ver las tres torres al usar el campo vertical estimado de 51°. Al ajustar la posición, el rumbo y la inclinación, conservamos ese campo. La proximidad visual no demuestra el punto de toma exacto. Un recorte o una óptica distinta también cambian las proporciones aparentes.

[Volver al ejercicio](../../README.md)
