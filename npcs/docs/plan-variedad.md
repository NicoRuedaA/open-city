# Plan de variedad de jugadores

Fecha: 23-12-2026. Punto de partida: `main`, commit `5098b00`.
Rama de trabajo: `feat/variety-v5`. Estado: **implementado**, incluido el relieve de la piel (paso 6), en la rama `feat/skin-relief`.

## Índice

1. [Objeto y alcance](#1-objeto-y-alcance)
2. [Reglas](#2-reglas)
3. [Situación de partida](#3-situación-de-partida)
4. [Código nuevo `SF7`](#4-código-nuevo-sf7)
5. [Pasos](#5-pasos)
6. [Frecuencias](#6-frecuencias)
7. [Criterios de aceptación](#7-criterios-de-aceptación)
8. [Riesgos](#8-riesgos)
9. [Decisiones](#9-decisiones)
10. [Material que puede aportar el usuario](#10-material-que-puede-aportar-el-usuario)
11. [Seguimiento](#11-seguimiento)
12. [Referencias](#12-referencias)

## 1. Objeto y alcance

Aumentar la variedad de los jugadores nuevos en cinco bloques, en este orden:

1. Pelo.
2. Equipación, con diseños, dorsales y escudos inventados.
3. Marcas y accesorios, con tatuajes de dibujo propio.
4. Filtros y modo «equipo».
5. Ropa de calle, barba, posturas y piel.

Quedan fuera: nombre en la espalda, publicidad, animación y cuerpos infantiles.

## 2. Reglas

- `SF1` y `SF2`: 0 píxeles distintos. No se edita nada en
  `crates/face-render/shaders/classic/`.
- `SF3` a `SF6`: conservan también su imagen, salvo el pelo negro, corregido por
  decisión del usuario (punto 11). Todo lo nuevo se activa solo en
  `SF7`.
- Escudos, dorsales y tatuajes son dibujos propios, hechos por código. No se
  copian clubes, marcas, tipografías ni tatuajes de personas reales, y no llevan
  texto ni símbolos políticos o religiosos.
- Sin tatuajes en jugadores menores de 18 años.
- Los cuerpos van siempre vestidos.
- Datos incluidos: como máximo 15 MB más que los 41,1 MB actuales.
- Nada derivado de `scans-raw/` se incluye sin una licencia comprobada que
  permita redistribuirlo con la licencia del proyecto.
- Ningún commit ni subida a GitHub sin petición expresa.

## 3. Situación de partida

Medido el 23-12-2026 en 40 000 jugadores nuevos (20 000 hombres y 20 000 mujeres,
de 16 a 40 años). «Opciones efectivas» es 1/Σp²: cuántas opciones igual de
frecuentes darían las mismas repeticiones.

| N.º | Límite | Medida | Causa en el código |
|---|---|---|---|
| V1 | Pocos cortes de pelo | 16 cortes. Con los rapados, 16,4 opciones efectivas en hombres y 10,7 en mujeres. En un equipo de 25, 19,2 hombres y 21,2 mujeres comparten corte | `GROOMS` en `hair/groom.rs`; el campo del código es de 4 bits y está lleno |
| V2 | Una sola equipación | 8 parejas de colores y un diseño | `KITS` en `profile.rs`; un color por prenda en `wardrobe.rs` |
| V3 | Pocas marcas y accesorios | El 64 % no lleva gafas, gorro, pecas ni cicatriz | Cicatriz: sí o no, en un solo sitio (`scarDist`). No existe lo demás |
| V4 | Sin control del conjunto | `batch` no filtra por sexo, edad ni piel; nada evita repeticiones | `random_profile` en `batch.rs` |
| V5 | Poca ropa de calle | 2 prendas de arriba, 2 de abajo y 2 zapatillas; 8 colores de camiseta | `Clothes::Street` en `wardrobe.rs` |
| V6 | Barba | 8 tipos (campo de 3 bits, lleno); su color depende del pelo | `facial_hair/beard.rs`, `appearance.rs` |
| V7 | Andar y correr, iguales en todos | La variación por semilla vale 0 en esas dos posturas | `at_ease` en `anatomy.rs` |
| V8 | Relieve de piel de una persona | 1 escaneo y 4 fotografías de iris | `skin-relief.png`, `irises.png` |

## 4. Código nuevo `SF7`

`SF7` es un código `SF6` con un campo más, `extras`, antes de la suma de control:

`SF7~estilo~identidad~aspecto~semilla~edad~presentación~color1~color2~rasgos~extras~control`

- `extras` lleva dos cifras hexadecimales por opción. Las últimas opciones con su
  valor neutro se omiten, como ya hace `Variation::encode`. Así, las opciones que
  se añadan después no exigirán otra versión.
- Opciones, en orden fijo:

| Grupo | Opciones |
|---|---|
| Pelo | corte nuevo, calvicie, mechas (tipo y color), patillas |
| Barba | tipo nuevo, tono |
| Marcas | cicatriz, vitíligo, tatuaje en brazo derecho, brazo izquierdo, pierna y cuello |
| Accesorios | pendientes, cinta, cristales oscuros |
| Equipo | diseño, colores de pantalón y medias, contorno y partición del escudo, símbolo |
| Jugador | dorsal, mangas, función (jugador, portero, capitán) |
| Calle | prenda de arriba, de abajo y calzado; 0 = según la semilla |

- El cuerpo elegido sigue en `SF5`, que admitirá la versión 7 en su último campo.
- `Profile::new` dará jugadores `SF7`. Con la misma semilla conservan la cabeza,
  la piel y los ojos de `SF6`; cambian el corte y lo nuevo.
- Las versiones anteriores del programa no leerán `SF7`. Se indicará en el README.

## 5. Pasos

### Paso 0. Línea base y código

1. Guardar imágenes de referencia con el programa actual: los 50 códigos clásicos
   y 60 códigos `SF3` a `SF6`, en retrato y cuerpo entero.
2. Añadir `extras.rs` a `face-core` y la lectura y escritura de
   `SF7`, con sus pruebas. Todavía sin efecto en la imagen.
3. Convertir las medidas del punto 3 en una prueba que se pueda repetir.

Archivos: `face-core/src/{code,profile,variation,feature}.rs`, `extras.rs` (nuevo),
`face-core/tests/`.

### Paso 1. Pelo (V1)

1. Dieciséis cortes nuevos, hasta 32:

| Técnica | Cortes |
|---|---|
| Solo valores en `GROOMS` | Undercut, flequillo recto, cortina, rizo con degradado, largo rizado, trenzas pegadas sin colas |
| Mapa de altura nuevo | High-top, cresta corta |
| Mechones cerrados, estructura nueva | Rastas cortas, rastas largas, twists, trenzas sueltas |
| Pelo recogido, a partir del moño actual | Coleta alta, coleta baja, semirrecogido, dos trenzas |

2. Calvicie de coronilla y entradas por grados (III vértex, IV, V y VI de la
   escala de Norwood), con pelo más fino en el borde.
3. Mechas: puntas, mechones, degradado de raíz a punta y sienes canosas.
4. Patillas cortas, medias y largas.
5. Gorros y cinta: aplastan también los cortes nuevos (`Cover`). Rastas largas y
   coletas no llevan gorro si el pelo lo atraviesa.

Archivos: `hair/{mod,groom,structures,scalp}.rs`, `appearance.rs`, `hair.frag`,
`mesh.frag` (cuero cabelludo pintado).

### Paso 2. Equipación (V2)

1. Coordenada nueva por vértice, la distancia alrededor del tronco, en el cuarto
   valor de `surface`, que hoy vale 0 en los cuerpos. El busto de los retratos
   usa la misma, para que el diseño coincida.
2. Doce diseños: liso, rayas anchas, rayas finas, aros, banda diagonal, mitades,
   cuartos, franja central, franja en el pecho, cuadros, mangas de otro color y
   hombros de otro color. Las dos mangas son iguales.
3. De 8 a 24 parejas de colores; pantalón y medias con tres combinaciones cada uno.
4. Dorsales del 1 al 99, con cifras propias:

| Lugar | Altura | Norma |
|---|---|---|
| Espalda | 28 cm (hombres) y 25 cm (mujeres) | 25–35 cm y 20–35 cm [1] |
| Pantalón | 12 cm | 10–15 cm [1] |
| Pecho | 12 cm | 10–15 cm [1] |
| Trazo | 3,5 cm en la espalda | 2–5 cm [1] |

   El color es el que más contrasta (ΔL ≥ 30). Si los dos colores de la camiseta
   difieren más de ΔL 25 en la zona del número, este va sobre un fondo liso [2].
   ΔL se calcula con el L* de CIELAB de los colores del código, no con
   espectrofotómetro. Las medidas se dividen por `Figure::scale`, porque el cuerpo
   se construye a escala de la cabeza.
5. Escudos inventados: 8 contornos × 6 particiones × 16 símbolos sencillos
   (estrella, torre, ancla, árbol, etc.), en los colores del equipo. Uno por
   camiseta, en el pecho y de 60 cm²; el máximo es de 100 cm² [3].
6. Manga larga, y manga corta con camiseta interior del color de la manga [5].
7. Portero: colores distintos a los del equipo [4][5], guantes y, a veces, pantalón
   largo [5]. El número 1 solo lo lleva un portero [1].
8. Brazalete de capitán de un solo color, con la letra «C» [5].

Archivos: `wardrobe.rs`, `piece.rs`, `outfit.rs`, `mesh.frag`, `scan.rs`,
`pipelines.rs`, `tools/build_marks.py` (nuevo) y `marks.png` (cifras, contornos,
símbolos y tatuajes).

### Paso 3. Marcas y accesorios (V3)

1. Tatuajes: 24 dibujos propios (geométricos, vegetales, animales sencillos y
   ornamentales) y mangas completas compuestas con ellos. En antebrazo, brazo,
   pantorrilla y cuello. La tinta se aplica al color de la piel, antes de la
   dispersión de la luz, con el borde algo difuso.
2. Vitíligo en tres grados, simétrico: contorno de ojos y boca, manos, codos y
   rodillas.
3. Cicatrices en cinco sitios: ceja (sin pelo en el corte), pómulo, frente, labio
   y barbilla.
4. Pendientes: bolita y aro pequeño, en una oreja o en las dos.
5. Cinta de pelo fina y ancha.
6. Gafas de sol: cristales oscuros sobre las monturas actuales, solo con ropa de
   calle.

Archivos: `accessories.rs`, `outfit.rs`, `facial_hair/brow.rs`, `wardrobe.rs`
(ángulo alrededor de brazos y piernas), `mesh.frag`, `mesh.uniforms.glsl`.

### Paso 4. Filtros y modo «equipo» (V4)

1. Opciones nuevas de `batch`: `--presentation`, `--age 18-35`, `--skin 1-4`,
   `--hair` y `--colors`.
2. `--team 25` y `Team::new` en `face-core`: misma equipación y mismo escudo,
   dorsales distintos, porteros con otros colores y un capitán.
3. Sin repeticiones: como máximo dos jugadores con el mismo corte y ninguna pareja
   con el mismo corte, color de pelo y barba.
4. Página «Equipo» en el editor, con guardado de los códigos.
5. Todas las opciones de `SF7` en el editor y en `bevy_face`.

Archivos: `batch.rs`, `main.rs`, `editor.rs`, `face-core/src/team.rs` (nuevo),
`bevy_face/src/lib.rs`.

### Paso 5. Ropa de calle (V5)

1. Arriba, de 2 a 6: camiseta, sudadera, sudadera con capucha caída, camisa con
   botones, polo y chaqueta de chándal cerrada.
2. Abajo, de 2 a 6: pantalón, pantalón corto, vaquero ajustado, pantalón de
   chándal con puño, falda y vestido (con su parte de arriba).
3. Falda y vestido necesitan un tubo de tela que hoy no existe: las prendas se
   cortan de la superficie del cuerpo (`Piece::cut`). Largo mínimo hasta la
   rodilla y malla corta opaca debajo.
4. Calzado, de 3 a 5 modelos: se añaden botín y zapatilla alta.
5. De 8 a 20 colores de arriba, con rayas y cuadros.

Archivos: `wardrobe.rs`, `piece.rs`, `cloth.rs`, `shoes.rs`, `mesh.frag`.

### Paso 6. Barba, posturas y piel (V6, V7, V8)

1. Barba: cuatro tipos nuevos (mosca, degradada, bigote largo y ancla) y tono
   propio, más claro, más oscuro o más rojizo que el pelo.
2. Andar y correr: tres momentos del paso por postura, amplitud e inclinación
   propias de cada jugador.
3. Tres posturas nuevas a partir de las animaciones ya disponibles (`esprintar`,
   `saltar`, `strafe_lateral`); la última sirve de guardia para el portero. No hay
   animación de chutar.
4. Iris: hasta tres fotografías más, si su licencia en Wikimedia Commons lo permite.
5. Relieve de piel: solo si se dispone del material del punto 10. Sin él, este
   punto no se hace y V8 queda limitado a los iris.

Archivos: `facial_hair/beard.rs`, `anatomy.rs`, `tools/body-poses.json`,
`tools/fit_body.py`, `tools/build_body.py`, `tools/build_irises.py`.

### Paso 7. Cierre

1. Repetir las medidas del punto 3 y todas las comprobaciones del punto 7.
2. Imágenes nuevas del README: equipos completos, diseños, cortes y tatuajes.
3. README, licencias, créditos y tabla de seguimiento.

Al terminar cada paso se comparan imágenes de antes y después.

## 6. Frecuencias

Todas se pueden cambiar a mano en cada jugador. «Diseño» significa que no se ha
encontrado una fuente: es un parámetro del generador, no un dato.

| Opción | Frecuencia | Origen |
|---|---|---|
| Tatuajes visibles, desde 18 años | 34 % | 160 de 472 jugadores de LaLiga 2018-2019 [6]. Para mujeres no hay fuente: se aplica el mismo valor |
| Lugar, entre los tatuados | Brazos 99 %, piernas 18,5 %, cabeza y cuello 12 % | [6] |
| Tinta negra | 83 % | [6] |
| Vitíligo | 0,67 % | Adultos; intervalo de 0,43 a 1,07 % [7] |
| Calvicie, grados IV a VI, hombres de 30 a 60 años | 12,9 % | 1 005 hombres de 30 a 50 años [8]. De 51 a 60 se aplica el mismo valor |
| Calvicie, grados IV o más, hombres menores de 30 | 1,4 % | 2 de 146, pacientes de dermatología: muestra no representativa [9] |
| Calvicie III vértex y calvicie en mujeres | 0 % | Solo a mano: no hay cifra de población general comprobada |
| Portero en jugador suelto | 8 % | Diseño |
| Porteros en un equipo de 25 | 3 | Diseño |
| Capitán | 1 por equipo | [5] |
| Pendientes | 12 % | Diseño |
| Cinta de pelo | 4 % | Diseño |
| Mechas | 8 % | Diseño |
| Manga larga o camiseta interior | 25 % | Diseño |
| Gafas de sol, solo de calle | 6 % | Diseño |
| Falda o vestido | 25 % en mujeres, 0 % en el resto | Diseño |
| Cicatriz | 7 % | Valor actual |

Observaciones sobre las fuentes:

- [6] El resumen publica un 36 %, pero 160 de 472 son un 33,9 %. Se usa el valor
  calculado. Solo se ha leído el resumen.
- [8] La tabla por edades suma 585 casos y el texto da 583.

## 7. Criterios de aceptación

Medido el 23-12-2026 con la versión final de la rama.

| Punto | Criterio | Antes | Resultado |
|---|---|---|---|
| Cortes, opciones efectivas | ≥ 28 en hombres y ≥ 18 en mujeres | 16,4 y 10,7 | 29,0 y 25,9 |
| Comparten corte en 25 jugadores al azar | ≤ 15 hombres y ≤ 19 mujeres | 19,2 y 21,2 | 13,8 y 14,7 |
| Equipaciones, opciones efectivas | ≥ 100 | 8 | 1 776 |
| Sin marcas ni accesorios, en retrato | ≤ 55 % | 64 % | 54,4 % hombres y 50,2 % mujeres |
| Sin marcas ni accesorios, en cuerpo entero | ≤ 42 % | 64 % | 31,3 % |
| Contraste del dorsal | ΔL ≥ 30 en 10 000 equipaciones, sin excepciones | — | Mínimo, 41,0 |
| Medidas de dorsal y escudo | Dentro de la norma en las alturas de 140 a 210 cm | — | Cumple; ver la tabla siguiente |
| Modo «equipo» | 1 000 equipos sin dorsales repetidos, con un capitán, el 1 en un portero y máximo dos jugadores por corte | — | Cumple en los 1 000 |
| Frecuencias del punto 6 | ± 1 punto en 20 000 jugadores | — | Cumple; diferencia máxima, 0,7 puntos |
| Ropa de calle, opciones efectivas | ≥ 5 veces el valor anterior | 248 | 7 133 hombres y 9 009 mujeres |
| Tela dentro del cuerpo | < 0,05 % en cada prenda y postura | 0,026 % | Máximo, 0,0403 % en 140 combinaciones |
| Calzado a través del pantalón | < 0,05 % | 0 % | Cumple |
| `SF1` y `SF2` | 0 píxeles distintos | 0 | 0 en 150 imágenes de 50 códigos |
| `SF3` a `SF6` | Diferencia máxima de 1 nivel de 255 | — | 0 en 240 imágenes de 60 códigos, antes de corregir el pelo negro (punto 11) |
| Tiempo, 12 imágenes de 400 px | Retratos ≤ 1,15 ×; cuerpos ≤ 1,25 × | 1,28 s; 4,13 s (equipación) y 4,99 s (calle) | 1,11 ×; 1,18 × y 1,10 × |
| Datos | ≤ 56,1 MB | 41,1 MB | 42,0 MB |
| Pruebas, `clippy` y `fmt` | Todo correcto | 41 pruebas | 59 pruebas, sin fallos ni avisos |
| Cortes, diseños, tatuajes y escudos | Revisión visual ampliada, de frente, perfil y espalda | — | Hecha |

Medidas tomadas en las imágenes, de frente y de espaldas, con jugadores de 140, 175 y
210 cm. La escala sale de la altura del jugador en la imagen:

| Elemento | Medida | Norma |
|---|---|---|
| Dorsal en la espalda, hombres | 30,1 a 30,4 cm | 25–35 cm [1] |
| Dorsal en la espalda, mujeres | 26,5 a 27,5 cm | 20–35 cm [1] |
| Número en el pecho | 12,4 a 13,4 cm | 10–15 cm [1] |
| Número en el pantalón | 10,1 a 10,6 cm | 10–15 cm [1] |
| Escudo | 52 a 62 cm² | ≤ 100 cm² [3] |

Observaciones sobre las medidas:

- **Ropa de calle, valor anterior:** calculado a partir de las probabilidades del
  código de `5098b00`, con las mismas cinco opciones que se cuentan ahora.
- **Tiempos:** mediana de cinco repeticiones, con el programa anterior y el actual
  alternados en el mismo equipo.
- **Tela:** la medida es exacta, por cruces de rayos. No se cuentan los puntos cuya
  piel más próxima está a su vez dentro de la pierna, en el pliegue de una rodilla
  doblada.

## 8. Riesgos

| Riesgo | Medida |
|---|---|
| Un escudo inventado se parece a uno real | Solo símbolos genéricos y sin letras; revisión visual de los 16 símbolos. No equivale a una búsqueda de marcas registradas |
| El dibujo se deforma en pliegues y axilas | Las coordenadas salen del patrón en reposo, no de la tela ya caída |
| Rastas y coletas atraviesan hombros o camiseta | Usan los obstáculos actuales del pelo largo; se mide el pelo dentro del cuerpo |
| La falda se pliega mal al correr | Se mide por postura; si no cumple, no se combina con esa postura |
| Más ramas en el shader aumentan el tiempo o alteran `SF3` a `SF6` | Medir tras cada paso; activar lo nuevo con un valor que valga 0 en los códigos anteriores |
| Códigos más largos | Hasta 66 caracteres más. `batch` usa el código como nombre de archivo: el más largo de las series del README mide 188, con un límite de 255 |
| `Profile::new` da otro jugador que antes con la misma semilla | Como en versiones anteriores: se guardan códigos, no nombres |

## 9. Decisiones

Tomadas por el usuario el 23-12-2026:

1. El plan incluye los cinco bloques, en el orden propuesto.
2. Equipación con diseños, dorsales y escudos inventados.
3. Tatuajes de dibujo propio.

4. Implementar el plan. Las preguntas que seguían abiertas se resuelven con la
   propuesta del plan:

| N.º | Pregunta | Solución aplicada |
|---|---|---|
| D1 | ¿Se aplica la Regla 4 a la equipación? Prohíbe accesorios peligrosos o sin cubrir y limita lo que cubre la cabeza al negro o al color de la camiseta, sin partes que sobresalgan [5] | Sí en cuerpo entero con equipación: sin pendientes, gorra, sombrero ni gafas de sol. No en retratos ni con ropa de calle |
| D2 | ¿Un jugador suelto lleva dorsal y escudo? | Sí, según su semilla |
| D3 | ¿Son válidas las frecuencias marcadas como «Diseño»? | Las del punto 6 |
| D4 | ¿Se aporta material para el relieve de la piel? | Ver el punto 10 |

## 10. Material que puede aportar el usuario

No bloquea los pasos 0 a 5. Para el relieve de piel vale una de estas dos opciones:

1. **Licencias** de los escaneos `01`, `02` y `03` de `scans-raw/heads/`: el texto
   que permita redistribuir obras derivadas junto a un programa con licencia
   GPL-2.0-only.
2. **Imágenes generadas** de adultos ficticios, por la misma vía que las de
   `scans-raw/ia/`: 16 imágenes, cuatro zonas de cuatro personas.

| Persona | Frente | Mejilla | Lateral de la nariz | Barbilla |
|---|---|---|---|---|
| A: 25 años, piel media | `A_01_forehead` | `A_02_cheek` | `A_03_nose_side` | `A_04_chin` |
| B: 25 años, piel oscura | `B_01_forehead` | `B_02_cheek` | `B_03_nose_side` | `B_04_chin` |
| C: 35 años, piel clara, poros grandes | `C_01_forehead` | `C_02_cheek` | `C_03_nose_side` | `C_04_chin` |
| D: 35 años, piel oscura, poros grandes | `D_01_forehead` | `D_02_cheek` | `D_03_nose_side` | `D_04_chin` |

Condiciones de cada imagen:

- PNG cuadrado, a la resolución original de la herramienta y sin ampliar: la
  ampliación añade detalle inventado.
- Unos 4 cm de piel de lado a lado; 2 cm en la nariz.
- Piel plana de frente, toda enfocada, con luz difusa uniforme: sin brillos, sombras,
  maquillaje, barba, vello largo, cicatrices ni lunares.
- Nombre de la herramienta y condiciones que permitan redistribuir las imágenes.

Estado el 23-12-2026: el usuario eligió la segunda opción y ha entregado las 16
imágenes. Para cambiarlas: `python tools/build_skin_micro.py scans-raw/ia`, revisar
en `PEOPLE` el recorte de cada una, para que no entren pliegues, y regenerar las
imágenes del README.

## 11. Seguimiento

| Paso | Estado | Resultado |
|---|---|---|
| 0. Línea base y código | Hecho | 390 imágenes de 110 códigos anteriores; `SF7` con 32 opciones |
| 1. Pelo | Hecho | 32 cortes, calvicie de Norwood, mechas y patillas |
| 2. Equipación | Hecho | 12 diseños, 24 parejas de colores, dorsales, escudos, manga larga, porteros y capitán |
| 3. Marcas y accesorios | Hecho | 24 dibujos y 4 mangas de tatuajes, vitíligo, cicatrices en cinco sitios, pendientes, cinta y gafas de sol |
| 4. Filtros y modo «equipo» | Hecho | Seis opciones de `batch`, `Team` y página «Team» del editor |
| 5. Ropa de calle | Hecho | 6 prendas de arriba, 7 de abajo, 4 modelos de calzado y 20 colores con rayas y cuadros |
| 6. Barba, posturas y piel | Hecho | 4 barbas y tono propio, 3 posturas, pasos variados y 3 iris. Relieve de piel de cuatro personas, con 16 imágenes (punto 10) |
| 7. Cierre | Hecho | README con sus 17 imágenes al día, licencias y medidas |

Cambios respecto a lo previsto:

1. **Pantalón largo de portero:** es un cuarto valor de la opción del pantalón, que
   solo usan los porteros. Lo lleva el 20 % (diseño), con media corta.
2. **Brazalete:** blanco o negro, según el color de la manga, y amarillo cuando la
   manga mezcla un color claro y uno oscuro. La diferencia mínima en 10 000
   equipaciones es de 52,5 unidades de CIELAB.
3. **Franja en el pecho:** solo en la parte delantera, para no cruzarse con el dorsal.

Relieve de la piel:

- **Reparto:** el 80 % de los jugadores lleva los poros de una de las personas A a D y
  el 20 %, los que ya había por edad. C y D, de poros grandes, son más probables
  cuanto mayor es el rasgo «pores». Depende de la semilla: el código no cambia.
- **Edad:** desde los 30 años el relieve por edad gana peso, hasta el 75 % a los 65.
- **Escaneo común:** su relieve baja hasta un 40 % en quien lleva poros propios.
- **Piel oscura:** la profundidad se iguala con la de la persona clara con poros del
  mismo tipo. Sin ello, el contraste de la imagen la multiplica por 2,1 a 3,8.
- **Alcance:** cambia los poros de `SF3` a `SF7`. `SF1` y `SF2`, 0 píxeles distintos en
  150 imágenes.

Defectos anteriores a este plan:

1. **Iris (sin corregir):** en los códigos `SF3` a `SF6`, cada iris mezcla dos
   fotografías.
2. **Pelo negro que parecía gris (corregido el 23-12-2026):** se veía sobre todo con
   piel oscura, también en jugadores jóvenes. Había tres causas: el brillo directo de
   cada cabello era demasiado ancho, el reflejo del ambiente era demasiado fuerte y el
   reflector que aclara las caras oscuras iluminaba también el pelo.
   - **Medida:** 18 cortes con pelo negro, piel `skin/07`, 20 años y luz de estudio. Los
     píxeles grises del pelo (L* mayor que 25 y croma menor que 8) bajan del 16,3 % al
     1,2 %, y la claridad media, de L* 15,3 a 6,3.
   - **Alcance:** por decisión del usuario cambia también en los códigos `SF3` a `SF6`
     guardados. `SF1` y `SF2` siguen con 0 píxeles distintos en 150 imágenes.

## 12. Referencias

1. UEFA, *Equipment Regulations*, en vigor desde el 1-6-2024, artículo 10
   (dorsales):
   <https://documents.uefa.com/r/kAuxpRxKhaqJDwAnTtB4CQ/_xmVDZGRigAabXoSDMpTsw>.
   No se ha comprobado si existe una edición posterior.
2. Ídem, artículo 54 (contraste):
   <https://documents.uefa.com/r/kAuxpRxKhaqJDwAnTtB4CQ/vSisGTV0rni~xadRa23HGw>.
3. Ídem, artículo 14 (escudo):
   <https://documents.uefa.com/r/kAuxpRxKhaqJDwAnTtB4CQ/2dWICY3_T9o~YJ2WnRZ3VA>.
4. Ídem, artículos 8 (colores y dibujos) y 9 (porteros):
   <https://documents.uefa.com/r/kAuxpRxKhaqJDwAnTtB4CQ/j0TPyb01ePOTzT_CpR5y_Q> y
   <https://documents.uefa.com/r/kAuxpRxKhaqJDwAnTtB4CQ/SaahzTBaCkcfaw0AwjomOw>.
5. IFAB, *Laws of the Game 2026/27*, Regla 4, páginas 67 a 71, edición publicada por
   The FA:
   <https://www.thefa.com/-/media/files/thefaportal/governance-docs/laws-of-the-game/2026-27/law-4-the-players-equipment.ashx>.
6. Kluger y Ahava, *Annales de Dermatologie et de Vénéréologie* 148(2) (2021),
   112-115, doi:10.1016/j.annder.2020.03.008:
   <https://www.em-consulte.com/article/1443937/tattoos-among-professional-football-players-in-the>.
7. Akl et al., *Estimating the burden of vitiligo*, The Lancet Public Health (2024),
   PubMed 38552651:
   <https://scholarlycommons.henryford.com/dermatology_articles/886>.
8. Krupa Shankar et al., *International Journal of Trichology* 1(2) (2009), 131-133,
   doi:10.4103/0974-7753.58556: <https://pmc.ncbi.nlm.nih.gov/articles/PMC2938575>.
9. Salman et al., *Anais Brasileiros de Dermatologia* 92(1) (2017), 35-40,
   doi:10.1590/abd1806-4841.20175241, tabla 1:
   <https://pmc.ncbi.nlm.nih.gov/articles/PMC5312176/>.
10. Planes anteriores: [`plan-cuerpo.md`](plan-cuerpo.md),
    [`plan-ultrarrealismo.md`](plan-ultrarrealismo.md) y
    [`plan-mejoras-visuales.md`](plan-mejoras-visuales.md).
