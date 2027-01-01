# Open City El Burgo de Osma: cómo se hizo un pueblo entero, casa a casa

Fecha: 30/12/2026

El Burgo de Osma (Soria) sale de un juego web propio de Javier Abad (aquí, «el juego web»). Se hizo en dos partes: primero, levantar el pueblo allí con datos públicos y comparando cada casa con su foto; después, traerlo a Open City. Se parece a [Murcia](murcia.md), porque también hay un programa que construye la ciudad en el navegador. Hay una diferencia grande: casi ninguna casa lleva una foto por fachada. Un programa de la tarjeta gráfica pinta el revoco, las ventanas, las persianas y las luces a partir de unos números.

Si quieres hacer un pueblo que se parezca al de verdad, lee el [apartado 3](#3-cómo-se-hizo-el-pueblo). Si ya tienes la ciudad en otro juego, ve al [apartado 4](#4-cómo-se-trajo-a-open-city).

## Índice
1. [Resultado y fuentes](#1-resultado-y-fuentes)
2. [Qué se aprovechó y qué se rehízo](#2-qué-se-aprovechó-y-qué-se-rehízo)
3. [Cómo se hizo el pueblo](#3-cómo-se-hizo-el-pueblo)
4. [Cómo se trajo a Open City](#4-cómo-se-trajo-a-open-city)
5. [Lo que hubo que añadir al juego](#5-lo-que-hubo-que-añadir-al-juego)
6. [Lo descartado](#6-lo-descartado)
7. [Errores y solución](#7-errores-y-solución)
8. [Para hacer otro pueblo así](#8-para-hacer-otro-pueblo-así)
9. [Pendiente y por confirmar](#9-pendiente-y-por-confirmar)

Los créditos y lo que es supuesto están en [`ciudades/burgo_de_osma/LEEME.md`](../../ciudades/burgo_de_osma/LEEME.md). Los programas que fabrican la ciudad dependen del juego web y no están en este repositorio. Aquí se cuenta el método y el porqué.

## 1. Resultado y fuentes

El pueblo entero a tamaño real, en 71 cuadrados de 256 × 256 m: el casco con su Catedral, Osma y su castillo al otro lado del Ucero, La Serna, Santa Lucía, los ensanches y el polígono; y, al sur, Uxama, la ermita de las Magdalenas, la Cruz del Siglo y el paseo de la Hoz del Abión. No se entra en las casas ni se rompen.

| Fuente | Qué se usa | Condiciones |
| --- | --- | --- |
| El juego web de Javier Abad | Casas, monumentos, muralla, puentes, mobiliario y tiendas de nombre inventado | Proyecto propio |
| OpenStreetMap | Calles, caminos y parte de los árboles | ODbL: por eso la ciudad entera es `ODbL-1.0` |
| Catastro | Planta y número de pisos de cada edificio | Reutilizable citando a la D. G. del Catastro |
| Catastro, fotos de fachada | Solo mirar y medir | No están en el proyecto: no está claro que se puedan publicar, y salen personas y matrículas |
| MDT (IGN) | Altura del suelo | CC BY 4.0 |
| Foto aérea PNOA (IGN) | Suelos, rayas, copas de árboles, tejados y color del campo | CC BY 4.0 |
| Poly Haven y ambientCG | Revoco, piedra, suelos, corteza y hojas | CC0 |
| Wikimedia Commons | Fotos de la Catedral, Santa Cristina, el Hospital de San Agustín y la Puerta de San Miguel | CC0, CC BY 4.0 y CC BY 2.0, con autor en el `LEEME.md` |
| Una persona que conoce el pueblo | Lo que los datos cuentan mal | Manda sobre cualquier mapa |

**De dónde sale este documento:** de las notas de trabajo del 28 y el 29/12, de los informes de cada tarea y de los commits. Las medidas son las que se anotaron entonces.

## 2. Qué se aprovechó y qué se rehízo

| Parte | Qué se hizo | Motivo |
| --- | --- | --- |
| Casas, monumentos y mobiliario | Se sacan del juego web | Es lo más valioso |
| Programas que pintan las fachadas | Se traducen al lenguaje del juego | Se conservan las habitaciones tras el cristal y las ventanas de noche |
| Suelo que se ve | El del juego web | Lleva el empedrado y las rayas medidas |
| Relieve | Las mismas alturas, en las mismas esquinas y sin suavizar | Las casas se hicieron sobre él: así ni flotan ni se hunden |
| Calles por las que se circula | Se adaptan, y no se dibujan (`hidden`) | El tráfico necesita su propia red; el dibujo ya viene en el modelo |
| Choques | Las paredes del juego web, una caja por pared | Dejan pasar por debajo lo que empieza en alto, como un soportal |
| 25 fachadas de monumentos | Se dibujan de nuevo por programa | En el juego web llevan fotos CC BY-SA, que se dejaron fuera |
| Peatones, tráfico y encargos | Nuevos | Dependen de cómo funciona Open City |

## 3. Cómo se hizo el pueblo

1. **Levantar los volúmenes.** La planta y los pisos del Catastro dan la forma de cada edificio, y el relieve del IGN lo pone a su altura. Con esto el pueblo ya se reconoce desde el aire, pero no desde la calle.
2. **Escribir una ficha por fachada.** Es una línea de texto, escrita mirando la foto: alto de cada planta, material, color, y sitio y tamaño de cada hueco. Un programa la convierte en casa. Hay ficha para 1.698 casas. Este es un ejemplo inventado:

   ```
   1234567 3.2,2.9,2.7 P:e8d9b0 z:.8:S | P@.2:1x2.1:ma E@.65:2.4x2.2:ma | B@.25,.75:1x2.1:ma | V@.25,.75:1x1.2:ma | al=mad
   ```

   Son tres plantas pintadas de crema con zócalo de sillar, puerta y escaparate abajo, dos balcones, dos ventanas y alero de madera.
3. **Comparar casa a casa.** Otro programa pone la foto y la captura del juego una al lado de la otra. Así se miraron 1.231 casas, y se corrigió la ficha cuando no casaba.
4. **Recorrer todas las calles.** 1.618 capturas a la altura de los ojos, dos por sitio y un sitio cada 42 m. Aquí salió lo que una foto de frente no enseña: tapias, aceras, coches aparcados y esquinas.
5. **Medir el suelo en la foto aérea.** Empedrados, rayas, tono del asfalto, tejados, filas de coches y árboles, copa a copa donde se distinguen.
6. **Hacer aparte lo que es único.** Catedral, muralla, castillo, plaza de toros, puentes y plazas tienen su propio programa, con medidas sacadas de fotos.
7. **Preguntar a quien lo conoce.** Fue lo que más errores gordos quitó (apartado 7).

## 4. Cómo se trajo a Open City

```mermaid
flowchart TB
  A["<b>El juego web</b><br/>Construye el pueblo en un navegador sin ventana"]
  B["<b>Lo que se pisa</b><br/>Relieve, calles, choques y paseos"]
  C["<b>Lo que se ve</b><br/>Modelos, texturas y programas de pintado"]
  D["<b>ciudades/burgo_de_osma</b>"]
  E["<b>Comprobar</b><br/>Las mismas vistas en los dos juegos"]
  A --> B --> D
  A --> C --> D
  D --> E
```

1. **Cuadrar las medidas.** Los dos juegos usan metros, con x al este y z al sur: bastó con desplazarlo. `x + 256`, `y − 59`.
2. **Sacar lo que se pisa.** Se abre la web sin ventana y se guardan paredes, relieve, calles y agua. De ahí salen `relief.toml`, `streets/`, `crowd/` y los choques.
3. **Arreglar la red de calles.** Se juntan los cruces pegados y se apartan los carriles de casas y postes. Una calle en la que no caben dos coches va en un sentido. La que no permite salir se queda sin tráfico.
4. **Sacar lo que se ve.** Se guarda la escena ya construida, cuadrado a cuadrado.
5. **Traducir los programas de pintado.** Los convierte `naga`, el traductor que usa el propio motor. Los números de cada material van aparte, en una tabla.
6. **Quitar lo que no se puede publicar.** Las 25 fachadas con foto CC BY-SA se cambian por dibujo propio. El programa se niega a seguir si queda alguna.
7. **Comprimir.** Los modelos grandes ocupan la quinta parte con zstd. Los primeros 49 cuadrados pesaban 326 MB.
8. **Comparar los dos juegos.** 21 sitios, de día y de noche, con la misma cámara en el juego web y en Open City.

Se empezó por el casco, en cuatro cuadrados. El resto se añadió cuando ese ya se veía y se recorría bien.

## 5. Lo que hubo que añadir al juego

Todo esto lo puede usar ya cualquier ciudad:

- Calles de un solo sentido, con sus rayas y sus flechas (`one_way`).
- Puentes que se cruzan en coche y andando, con paso por debajo (`[[bridge]]`).
- Calles que dirigen el tráfico sin dibujarse, para cuando el suelo viene en un modelo (`hidden`).
- Cuadrados sin calles, para campo o parques.
- Ficheros de ciudad comprimidos con zstd.
- Materiales pintados por programa.
- Color propio para el agua de un río.
- Arreglos en los cruces: dos giros que se rozan ya se ceden el paso.

**Cómo cambió al unirlo.** La ciudad traía piezas de motor propias, y Nico las adaptó para que haya un solo sistema (decisión 2.54). Conviene saberlo **antes** de empezar otra:

| Venía en la ciudad | Cómo quedó |
| --- | --- |
| Los programas de pintado, en su carpeta | En el juego, en `assets/materials/pintados` |
| A cuántos metros se ve cada pieza, escrito en 24.933 piezas | La pieza dice su tamaño y el juego decide la distancia (`data/detalle.toml`) |
| Su propia forma de montar los cuadrados cercanos | La misma que las demás ciudades |
| El sol calculado para su sitio y su fecha | Fuera, pendiente de decidir. Tiene la misma luz que las demás |

## 6. Lo descartado

| Descartado | Motivo | En su lugar |
| --- | --- | --- |
| Imágenes de Google | Sus condiciones no lo permiten | Foto aérea del IGN |
| Las fotos del Catastro como textura | No está claro que se puedan publicar, y salen personas y matrículas | Mirarlas y escribir la ficha |
| Una textura guardada por fachada | Solo el casco ocuparía entre 150 y 600 MB, según el cálculo, y se perderían las habitaciones y las ventanas de noche | Traducir los programas de pintado |
| Fotos CC BY-SA en monumentos | Para no mezclar su licencia con la de la ciudad | Dibujo propio, con medidas tomadas mirándolas |
| Enviar solo el casco | El pueblo se cortaba de golpe | El pueblo entero |
| Coches en todas las calles | En muchas del casco no caben | 19 tramos cerrados al tráfico y 48 de un sentido, según el ancho |
| Que todas las casas se rompan | Se probó con una: 1,8 MB. Todas serían unos 3 GB, y de cerca se ve peor | Ninguna, de momento |

## 7. Errores y solución

**Al hacer el pueblo**

| Síntoma | Causa | Solución |
| --- | --- | --- |
| Los soportales de la Calle Mayor estaban en el lado contrario | OpenStreetMap lo dice al revés | Corregirlo. No fiarse del mapa para una fachada sin una foto delante |
| Faltaban entradas a la Calle Mayor | Los pasadizos no salen en los datos | Lo dijo quien conoce el pueblo: San Agustín y el Arco del Cubo |
| El suelo de la Plaza Mayor era el de antes | La foto era de 2017 y la plaza se reformó en 2022 | Mirar la fecha de cada foto antes de medir en ella |
| Un camino junto al río iba 80 m por debajo del agua | El eje del río, sacado del relieve, se salía de su cauce en un recodo y pisaba el camino | Un programa que compara, cada 2 m, la altura de cada camino con la del agua |
| Casas correctas sobre el plano y raras desde la acera | Solo se habían mirado de frente | Recorrer la calle a la altura de los ojos |

**Al traerlo**

| Síntoma | Causa | Solución |
| --- | --- | --- |
| **En 21 de 48 arranques faltaban casas y suelos enteros**, cada vez en un sitio | Casi seguro, un tope a lo que se sube a la tarjeta gráfica en cada fotograma, puesto para evitar tirones: dejaba piezas sin dibujar | Repasar cada pieza poco después de ponerla: 0 fallos en 60 arranques. Al unirlo, además, el tope pasó a contar por segundo |
| Ese mismo fallo parecía carga lenta | Se miraba una sola captura por sitio | Arrancar muchas veces y comparar las imágenes entre sí |
| Una medida dio «0 fallos» y era falsa | El programa abría la carpeta de otra copia y enseñaba Palma | Que la prueba compruebe qué ciudad se ha abierto y cuente como fallo cada foto que falte |
| Calzada y aceras dibujadas dos veces | El juego ponía las suyas sobre las del modelo | `hidden = true` en las calles |
| Faltaba la portada de la Catedral | Al sacar la escena se perdía la fachada que daba la espalda a la cámara | Sacar todas, miren a donde miren. Se vio al comparar los dos juegos |
| Coches que chocaban en cruces torcidos | Dos calles casi alineadas daban una curva de decenas de metros | Acortar la curva y contar como cruce los giros que se rozan |
| Pruebas que se quedaban colgadas al lanzarlas juntas | Compartían la ciudad y los hilos de trabajo | Que se esperen unas a otras |
| Faroles apagados de noche, árboles sin ramas finas, escaparates velados y pasos de cebra hundidos en el asfalto | Fallos del programa de exportación | Corregirlo allí y volver a sacar los sombreadores y las luces. Ningún modelo ni textura cambia |
| Más de diez pruebas fallaban en una copia nueva | Faltaban los modelos de Git LFS | `git lfs pull` antes de probar |

**Medido** el 29/12 en la versión enviada, antes de unirla, con una RX 7900 XTX, a 1280 × 720 y calidad alta: entre 113 y 242 imágenes por segundo en las 42 vistas, con 3,9 GB de memoria de vídeo como mucho. En una gráfica modesta no se ha medido.

## 8. Para hacer otro pueblo así

- [ ] He empezado por una calle y no paso a la siguiente hasta que se parece.
- [ ] Tengo una foto de cada fachada, aunque solo sea para mirarla, y sé de qué año es.
- [ ] Lo que sé de cada casa está en una línea de texto, no en un modelo hecho a mano.
- [ ] He comparado foto y juego con la misma vista, y he andado la calle a la altura de los ojos.
- [ ] Alguien que conoce el pueblo lo ha mirado.
- [ ] He mirado la licencia de **cada** foto, no la de la página.
- [ ] He apuntado qué está medido, qué es supuesto y qué es inventado.
- [ ] La ciudad es solo mapa. Lo que le falta al juego lo he propuesto aparte y para todas.
- [ ] He arrancado el juego muchas veces, no una, y he mirado las capturas de día y de noche.

**La lección principal:** los datos dan un pueblo parecido; lo que lo convierte en ese pueblo es mirar cada casa y preguntar a quien vive allí. Los errores más visibles estaban en datos que parecían buenos.

## 9. Pendiente y por confirmar

**Fallos conocidos**
- `OC_PRUEBA=cuestas` falla en «tráfico» en 2 de 3 pasadas: algún coche se separa del suelo hasta +0,18 m, en (−636, −47); el límite es 0,15. Causa sin averiguar.
- La Catedral tiene 707.554 triángulos, y otros 92 edificios pasan también del límite del proyecto.
- Sin comprobar si los huecos al arrancar siguen a cero con el sistema de carga adaptado.

**Supuesto, sin confirmar**
- Las traseras, las medianeras y las casas sin foto.
- Los sentidos únicos: salen del ancho de la calle, no de sus señales.
- El interior del pasadizo de San Agustín y la salida trasera del pasaje de la casa del escudo.
- El color de la luz del castillo y el horario de los focos deportivos.

**Por decidir**
- El sol de cada sitio y fecha.
- Las 25 fachadas redibujadas no las ha revisado nadie que sepa de leyes. La lista está en [`FACHADAS_REDIBUJADAS.md`](../../ciudades/burgo_de_osma/FACHADAS_REDIBUJADAS.md).
