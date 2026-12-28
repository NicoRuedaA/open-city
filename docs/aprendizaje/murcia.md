# Open City Murcia: cómo se trajo una ciudad hecha para otro juego

Fecha: 28/12/2026

Murcia sale sobre todo de [murcia3d](https://github.com/mazarzycki/murcia3d), un juego de navegador hecho por mazarzycki. Sus edificios no están guardados como modelos: los fabrica su programa al abrirse. Por eso se arranca ese programa, se le pide que construya la ciudad y se guarda el resultado en el formato de Open City. Las calles, el tráfico, los choques y el terreno se hacen de nuevo.

Si el mapa que quieres traer son datos (planos, alturas, listas de edificios) y no un programa, el ejemplo es [Santander](santander.md).

## Índice
1. [Resultado y fuentes](#1-resultado-y-fuentes)
2. [Qué se aprovechó y qué se rehízo](#2-qué-se-aprovechó-y-qué-se-rehízo)
3. [Cómo se trajo, paso a paso](#3-cómo-se-trajo-paso-a-paso)
4. [Lo que hubo que añadir al juego](#4-lo-que-hubo-que-añadir-al-juego)
5. [Lo descartado](#5-lo-descartado)
6. [Errores y solución](#6-errores-y-solución)
7. [Para traer otro mapa así](#7-para-traer-otro-mapa-así)
8. [Pendiente](#8-pendiente)

Las órdenes exactas para rehacerla están en [`tools/ciudades/murcia/LEEME.md`](../../tools/ciudades/murcia/LEEME.md). Aquí se cuenta el porqué.

## 1. Resultado y fuentes

Cuatro cuadrados de 256 × 256 m a tamaño real: la Catedral y Belluga, la Gran Vía y el Puente Viejo, Santa Catalina y San Bartolomé, y Trapería con Santo Domingo. Hay nueve casas en las que se entra y que se rompen. También se entra en la Catedral y en un ático.

| Fuente | Qué se usa | Condiciones |
| --- | --- | --- |
| murcia3d, de mazarzycki (versión `8fda0c2`) | Edificios, Catedral, fuentes, puentes, barcas y salas | Permiso de su autor, confirmado el 27/12. Su repositorio no trae licencia |
| [murcia-3d](https://github.com/Fedeparg/murcia-3d), de Fedeparg | Iglesias de San Bartolomé y San Lorenzo | Unlicense, menos su carpeta `app/data` |
| Catastro INSPIRE | Planta, pisos y año de las casas | Reutilizable citando a la D. G. del Catastro |
| Foto aérea PNOA (IGN) | Guía para trazar calles, suelos, río y árboles | CC BY 4.0; la foto no se guarda en el proyecto |
| MDT05 (IGN) | Altura del suelo, un punto cada 5 m | CC BY 4.0 |
| CartoCiudad (IGN) | Nombres de las calles | CC BY 4.0 |

La ciudad se publica como CC-BY-4.0, y eso condicionó todo el trabajo: no puede llevar nada de OpenStreetMap.

**De dónde sale este documento:** de git, de las guías del proyecto y de las conversaciones y notas de trabajo del 27/12 y de la mañana del 28/12. No se han encontrado las conversaciones de la tarde del 28; ese tramo sale solo de git y de las guías.

## 2. Qué se aprovechó y qué se rehízo

Un mismo proyecto puede mezclar materiales con condiciones distintas. murcia3d toma las plantas del Catastro, que sirven, y las calles, comercios, árboles y arriates de OpenStreetMap, que habrían obligado a cambiar la licencia de la ciudad entera.

| Parte | Qué se hizo | Motivo |
| --- | --- | --- |
| Edificios, Catedral, fuentes y puentes | Se sacan de murcia3d | Es lo más valioso, y sus plantas son del Catastro |
| Calles, aceras, suelos y árboles | Se trazan de nuevo sobre la foto aérea | Los originales salen de OpenStreetMap |
| Nombres de tiendas | Inventados | Los originales son comercios reales sacados de OpenStreetMap |
| Tráfico, peatones y encargos | Nuevos | Dependen de cómo funciona Open City |
| Choques | Nuevos, a partir de las plantas y de lo que declara murcia3d | Un modelo solo se ve: no para a nadie |
| Agua, chorros, bandera y luces | Los hace Open City en los mismos sitios | Se mueven, y un modelo guardado está quieto |
| Dos iglesias | Se cambian por las de Fedeparg | Mejor modelo |
| Nueve casas | Se quitan del modelo y las levanta el generador del juego | Un modelo traído no se rompe ni tiene interior |
| Terreno | Nuevo, con las alturas del IGN | murcia3d está hecho sobre un suelo llano |

## 3. Cómo se trajo, paso a paso

```mermaid
flowchart TB
  A["<b>murcia3d</b><br/>Construye la ciudad en un navegador sin ventana"]
  B["<b>exporta.ts</b><br/>Tira lo de OpenStreetMap y guarda modelos y dibujos"]
  C["<b>Catastro</b><br/>Nueve casas con interior"]
  D["<b>Foto aérea</b><br/>Calles, suelos, árboles y paseos"]
  E["<b>Alturas del IGN</b><br/>Terreno"]
  F["<b>ciudades/murcia</b><br/>Todo apoyado en el terreno, con sus choques"]
  A --> B --> F
  C --> F
  D --> F
  E --> F
```

1. **Elegir un cuadrado.** Se empezó solo por la Catedral, Belluga y la Glorieta. Los otros tres llegaron cuando el primero funcionaba.
2. **Cuadrar las medidas.** Los dos proyectos usan metros, con x al este y z al sur, así que bastó desplazarlo: `x + 434`, `z + 120`. Es lo primero que hay que resolver, porque todo lo demás depende de ello.
3. **Sacar los modelos.** `exporta.ts` se mete en una copia de murcia3d y `corre.mjs` lo abre en un navegador sin ventana. Primero borra lo que viene de OpenStreetMap y después guarda las casas de cada cuadrado en `.glb`. También deja las plantas en un archivo aparte, para los pasos siguientes.
4. **Adaptar los materiales.** Las texturas se guardan una sola vez, comprimidas, y las comparten todos los modelos. Los colores se bajan un poco, porque la luz de Open City es más fuerte.
5. **Hacer las casas en las que se entra.** `casas.py` las crea con datos del Catastro y las apunta en una lista para que el paso 3 no las dibuje también.
6. **Trazar la ciudad.** `traza.py` escribe calles, suelos, mobiliario y paseos, con medidas tomadas sobre la foto aérea.
7. **Dar altura al suelo.** `suelo.py` convierte las alturas del IGN en `relief.toml`. Las alturas vienen casi redondeadas al metro, así que se busca la superficie más suave que encaja con ellas. Casas, iglesias y fuentes se dejan a nivel.
8. **Subir los modelos al terreno.** `levanta.py` sube cada punto lo mismo que el suelo que tiene debajo y entierra los muros 15 cm para que no queden rendijas.
9. **Poner paredes invisibles.** `choques.py` las levanta sobre las plantas. Los tramos largos se parten en trozos de menos de 4 m para que sigan la cuesta.
10. **Colocar lo especial y comprobar.** `piezas.py` coloca la Glorieta, el embarcadero y las salas; `mapa.py` dibuja el minimapa. Después se valida, se recorre y se simula el tráfico.

## 4. Lo que hubo que añadir al juego

Todo esto lo puede usar ya cualquier ciudad:

- Cajas de choque giradas y suelos con formas entrantes.
- Huecos en el suelo, para un río más bajo que la calle.
- Agua, chorros, banderas, focos y ventanas que se encienden de noche.
- Puertas que llevan a una sala interior.
- Rótulos propios de cada ciudad.
- Piezas que dejan de dibujarse a cierta distancia.
- Coches que pasan de un cuadrado a otro. La primera versión se cambió al unir las ramas por la de Santander, para no mantener dos sistemas.

Las cuestas llegaron con el sistema hecho para Santander.

## 5. Lo descartado

| Descartado | Motivo | En su lugar |
| --- | --- | --- |
| Copiar una de las Murcias ajenas entera | Están hechas para otros programas y sus calles tienen otra licencia | Aprovechar los modelos y rehacer el resto |
| Datos de OpenStreetMap | La ciudad tendría que pasar a ODbL-1.0 | Foto aérea, Catastro y CartoCiudad. Queda para una segunda versión |
| Carpeta `app/data` de Fedeparg | Lleva OpenStreetMap y alturas de uso no comercial | Alturas del IGN |
| [murcia-calle-a-calle](https://github.com/antroc/murcia-calle-a-calle), de antroc | Solo está publicada la web, sin modelos ni licencia | Nada, hasta que lo comparta |
| Coches por el Puente Viejo | No caben los dos carriles con los márgenes del comprobador | Se cruza a pie |
| Calle corta con semáforo junto a la avenida | Atascaba toda la avenida | Se quitó |
| Nave de la Catedral en su sitio real | No cabe dentro de la planta | Está 200 m más arriba, y se llega por la puerta |

## 6. Errores y solución

**Al traer el mapa**

| Síntoma | Causa | Solución |
| --- | --- | --- |
| Faltaban fuentes, estanques, bandera y embarcadero | Se tiró la Glorieta casi entera por creerla de OpenStreetMap; solo lo eran los arriates | Leer de dónde sale **cada pieza** y recuperar lo demás |
| Sacar los modelos tardaba 64 s | Había 730 materiales casi iguales | Agruparlos en 43: 7 s |
| Piedra demasiado blanca | La luz de los dos juegos es distinta | Bajar los colores al sacar los modelos |
| Un puente con el nombre equivocado | Se dio por hecho que era el Puente Viejo | Es la pasarela Miguel Caballero; contrastar los nombres con una fuente |
| Se perdió el programa que trazó las primeras calles | Estaba en una carpeta temporal y el ordenador se reinició | Guardar los programas en `tools/ciudades/<ciudad>/` |

**Al jugar**

| Síntoma | Causa | Solución |
| --- | --- | --- |
| Choques al dar la vuelta al final de una calle | La parte trasera del coche atajaba por el otro carril | Corregido en el juego para todas las ciudades |
| Coches adelantando en plena vuelta | No se había indicado el sitio libre de cada carril (`room`) | Indicarlo en la calle |
| El autobús no circulaba | Solo tenía una parada | Hacen falta dos |
| Ventanas y estanques en blanco puro de noche | El brillo propio no se atenúa como el resto de la luz | Bajarlo mucho: unos 2,4 en ventanas y 0,9 en agua |
| El comprobador veía una pared en una puerta libre | Confundía la nave, 200 m más arriba, con algo a pie de calle | Tener en cuenta la altura |
| El tablero y los pretiles del Puente Viejo no paraban a nadie | Solo se dibujaban | Las franjas de más de 0,3 m de alto ahora chocan |
| Fluidez de 26 a 41 imágenes por segundo de noche | Otros programas ocupaban el ordenador | Repetir con el equipo libre: 60, el tope de la pantalla, en diez sitios |

La última medida es del 28/12, a 1920 × 1080 con una RTX 4060.

## 7. Para traer otro mapa así

- [ ] Tengo permiso o licencia del proyecto, por escrito.
- [ ] Sé de dónde sale cada tipo de pieza, no solo el proyecto en conjunto.
- [ ] He anotado la versión exacta que copio.
- [ ] Sé pasar de sus coordenadas a las del juego, y lo he comprobado con dos puntos conocidos.
- [ ] He empezado por un solo cuadrado de 256 × 256 m.
- [ ] Mis cambios están en programas dentro de `tools/ciudades/<ciudad>/`, para repetirlos si el original mejora.
- [ ] He comparado el resultado con el original y he anotado lo que falta y por qué.
- [ ] Los choques, las calles y los paseos son nuevos y están probados andando y en coche.
- [ ] `validate` acaba sin errores y el tráfico simulado no choca ni se atasca.

**La lección principal:** comparar con el original al terminar. Faltaba casi toda la Glorieta y no se vio hasta que se hizo esa comparación.

## 8. Pendiente

- Una segunda versión más detallada con OpenStreetMap, que tendría que publicarse como ODbL-1.0.
- Comparar la Catedral, el Palacio, el edificio Moneo, el Ayuntamiento y el suelo de Belluga con los de Fedeparg.
- Las calles del primer cuadrado se editan a mano, porque su programa se perdió.
- Solo se rompen las nueve casas del generador, y en ellas se pisan la planta baja y la primera.
- Las calles con coches son todas de dos sentidos.
- No consta en el proyecto una copia escrita del permiso de mazarzycki.
