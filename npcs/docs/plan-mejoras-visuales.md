# Plan de mejoras visuales de caras y cuerpos

Fecha: 23-12-2026. Rama de trabajo: `feat/ultrarealism-v4`.

## Índice

1. [Objeto y alcance](#1-objeto-y-alcance)
2. [Reglas](#2-reglas)
3. [Situación de partida](#3-situación-de-partida)
4. [Pasos](#4-pasos)
5. [Criterios de aceptación](#5-criterios-de-aceptación)
6. [Riesgos](#6-riesgos)
7. [Decisiones tomadas](#7-decisiones-tomadas)
8. [Seguimiento](#8-seguimiento)
9. [Referencias](#9-referencias)

## 1. Objeto y alcance

Corregir los defectos detectados el 23-12-2026 al revisar, ampliadas, las 13
imágenes del README y al medir la geometría de 240 a 300 jugadores. El plan
abarca todos los puntos de aquella revisión: prioridad alta, media y baja.

Quedan fuera las funciones nuevas (animación, prendas nuevas, equipaciones).

## 2. Reglas

Siguen vigentes las de [`plan-ultrarrealismo.md`](plan-ultrarrealismo.md):

- Los códigos `SF1` y `SF2` no cambian: 0 píxeles distintos. No se edita nada en
  `crates/face-render/shaders/classic/`.
- Los códigos `SF3`, `SF4` y `SF5` conservan identidad y medidas del cuerpo. La
  expresión, la luz y el acabado de su imagen sí pueden cambiar.
- Datos incluidos: como máximo 35 MB más que los 36,6 MB iniciales.
- Tiempo por retrato de 400 píxeles: como máximo 1,35 veces el inicial (3,2 s
  para 60 retratos).
- Nada derivado de `scans-raw/` se incluye sin una licencia comprobada.
- Nada se sube a GitHub sin petición expresa.

## 3. Situación de partida

| N.º | Defecto | Medida | Causa comprobada en el código |
|---|---|---|---|
| A1 | Ojos entrecerrados | Abertura media 6,4 mm con la expresión habitual; 39 % por debajo de 6,1 mm. Referencia: 9,29 ± 1,1 mm entre 20 y 39 años [1] | La abertura de cada cabeza sale del modelo sin corregir; `squint` y la caída por edad se suman (`expression.rs`, `aging.rs`) |
| A2 | Gesto triste en reposo | En «neutral», el 99 % tiene las comisuras por debajo de la línea de los labios: −2,5 ± 1,2 mm | La cabeza media ya las tiene bajas; edad y asimetría restan más |
| A3 | Cejas en bloque gris azulado | 4 de 6 primeros planos | En el centro, los pelos son paralelos y reflejan la luz a la vez (`hair.frag`, lóbulo R y reflejo ambiental) |
| A4 | Mirada apagada | Reflejo de la lámpara en 2 de 6 primeros planos | El párpado tapa el punto reflejado; pestañas aclaradas por `fibre * 1.35` y luz de contorno sin sombra |
| A5 | Sombras cegadas en piel oscura | Cuello 2–4 de 255 | Oclusión elevada a 1,2 y curva de contraste, sin suelo de luz rebotada |
| A6 | La cabeza no crece con la estatura | 8,0 cabezas de media en hombres, hasta 9,29 | `anatomy.rs`: «The head keeps its size» |
| A7 | Cuerpos pesados para futbolistas | IMC estimado 26,6 ± 4,1 (h) y 23,8 ± 3,6 (m). Referencia: 23,3 ± 1,3 y 21,8 ± 1,7 [2] | `physique.rs` se calibró con población militar (ANSUR II) [3] |
| A8 | Misma postura y mismas manos | 12 de 12 jugadores | Una sola postura de pie, pulgar casi sin flexión y muñeca doblada dos veces (`build_body.py`) |
| M1 | La zapatilla atraviesa el bajo | 1 de 12 | El apoyo de la tela no incluye lengüeta ni cordones; la prueba no lo mide |
| M2 | Pico doblado en el faldón | 1 de 12 | La tela no detecta sus propios pliegues invertidos |
| M3 | Borde de sombra escalonado en tela clara | Todas las prendas claras | Mapa de sombra con núcleo mínimo de 1,25 texeles para un volumen de 2 m |
| M4 | Trenzas separadas del cráneo, rectas y paralelas | Todas las trenzas | Eje a 0,55 anchos sobre el cráneo y caída en línea recta (`structures.rs`) |
| M5 | Rejilla rojiza bajo el flequillo | 1 de 6 | Sombra de mechones sobre la piel, teñida de rojo por `skinShadow` |
| M6 | Mechones grises en melena castaña, bigote oscuro en barba rubia, puntas pixeladas | 3 imágenes | Reflejo neutro del cabello; tono por pelo y sombra bajo la nariz; ancho mínimo en píxeles con cobertura por muestras |
| M7 | Dientes verdosos, en bloque y con borde negro | Sonrisas | Esmalte 0,80/0,70/0,58, separación demasiado oscura y hueco detrás de los dientes |
| M8 | Borde de sombra naranja | Nariz y cuello | Alcance del rojo en `skinShadow` y `scatter.frag` sumados |
| M9 | Granos planos | Todos | Solo cambian el color, no el relieve |
| B1 | Cuello de la camiseta rígido | Cuerpos enteros | Aro que sigue un plano alejado del cuello |
| B2 | Pliegues iguales y pectorales marcados | Retratos y cuerpos | Mismo campo de ruido; tela sin holgura en el pecho |
| B3 | Pantalón sin bolsillos, bragueta ni cinturilla | Cuerpos enteros | No están dibujados |
| B4 | Estadio irreconocible | Lugar «stadium» | Desenfoque igual en todos los lugares |
| B5 | Gafas sin reflejo visible | Accesorios | Recubrimiento al 45 % y transparencia total |
| B6 | Jugador poco adecuado en el README | Peinados y expresiones | Semilla 4007: cejas casi invisibles |

## 4. Pasos

### Paso 1. Rostro en reposo (A1, A2)

1. Medir en cada cabeza, tras forma y edad, la abertura de los ojos y la altura
   de las comisuras.
2. Llevar ambas a un objetivo: media de la referencia según la edad, más la
   mitad de la desviación propia de la cabeza. Así cada jugador sigue siendo
   distinto.
3. Definir por expresión la abertura y la altura de comisuras respecto al
   reposo, en lugar de depender solo de los movimientos del modelo.

Archivos: `crates/face-core/src/{expression,aging,model}.rs`.

### Paso 2. Cejas (A3)

1. Separar cejas y barba en `hair.frag` y retirar el brillo conjunto.
2. Variar inclinación, tono y altura de cada pelo; dejar ver piel entre ellos.
3. Suavizar el paso entre el inicio y el cuerpo de la ceja.

Archivos: `hair.frag`, `modelled.rs`, `model.rs` (uniformes).

### Paso 3. Mirada (A4)

1. Reflejo de la lámpara visible en la parte alta del iris en todas las
   expresiones con el ojo abierto.
2. Pestañas con el color del cabello, sin aclarado.
3. Lagrimal sin contorno negro y esclerótica sin tono lila.

Archivos: `mesh.frag`, `portrait.rs`, `eyes.rs`.

### Paso 4. Piel (A5, M5, M8, M9)

1. Suelo de luz rebotada en las zonas ocluidas, mayor en piel oscura.
2. Reducir el tinte rojo del borde de sombra y anularlo bajo mechones finos.
3. Granos con relieve, borde irregular y centro.
4. Revisar las manchas pálidas y la muesca oscura de la mandíbula.

Archivos: `mesh.frag`, `scatter.frag`.

### Paso 5. Cabello, barba y dientes (M4, M6, M7)

1. Trenzas apoyadas en el cráneo; las que cuelgan, con caída, longitud y giro
   propios.
2. Reflejo del cabello con parte de su color; tono uniforme entre bigote y barba.
3. Puntas finas en cuerpo entero sin píxeles sueltos.
4. Esmalte neutro, separación más suave y sin hueco negro.

Archivos: `structures.rs`, `groom.rs`, `hair.frag`, `mesh.frag`, `portrait.rs`.

### Paso 6. Proporción y complexión (A6, A7)

1. Cabeza proporcional: pendiente relativa de 0,40 respecto a la estatura
   (longitud sellion–mentón frente a estatura, ANSUR II, 4 082 hombres y 1 986
   mujeres: 0,42 y 0,41) y factor de 1,05 en hombres (122,6 frente a 116,1 mm).
   Los retratos no cambian: varía la escala del cuerpo respecto a la cabeza.
2. Complexión de futbolista para los jugadores nuevos, con un código nuevo,
   `SF6`. Los códigos `SF3`, `SF4` y `SF5` conservan su cuerpo.

Archivos: `anatomy.rs`, `lib.rs` (body-core), `physique.rs`, `profile.rs`,
`code.rs`, `camera.rs`, `bevy_face`, `face-app`.

### Paso 7. Postura y manos (A8)

1. Varias formas de estar de pie, elegidas por la semilla: brazos sueltos, una
   mano en la cadera, manos en las caderas y brazos cruzados o a la espalda si la
   tela lo permite.
2. Muñeca recta, pulgar recogido y flexión propia de cada mano.
3. Separación de pies propia de cada jugador.

Archivos: `tools/body-poses.json`, `tools/build_body.py`, `anatomy.rs`.

### Paso 8. Ropa (M1, M2, M3, B1, B2, B3)

1. La tela del pantalón se apoya también en lengüeta y cordones. La prueba de
   penetración mide además calzado contra pantalón.
2. Detectar y alisar los pliegues invertidos del faldón.
3. Núcleo mínimo de sombra mayor en cuerpos enteros.
4. Cuello de la camiseta apoyado en la base del cuello y sin esquinas.
5. Holgura en el pecho y pliegues propios de cada jugador.
6. Bolsillos, bragueta y cinturilla.

Archivos: `wardrobe.rs`, `cloth.rs`, `lib.rs`, `outfit.rs`, `mesh.frag`.

### Paso 9. Fondo y gafas (B4, B5)

1. Desenfoque propio de cada lugar.
2. Reflejo del entorno visible en los cristales.

Archivos: `background.frag`, `portrait.rs`, `mesh.frag`.

### Paso 10. Cierre (B6)

1. Medir de nuevo, ejecutar pruebas, `clippy`, `fmt` y la comparación completa.
2. Regenerar las imágenes del README con un jugador más adecuado.
3. Actualizar README, licencias y tablas de seguimiento.

## 5. Criterios de aceptación

| Punto | Criterio |
|---|---|
| A1 | «Neutral»: media entre 8,2 y 9,3 mm. Con la expresión habitual, menos del 10 % por debajo de 6,1 mm |
| A2 | «Neutral»: media entre −0,8 y +0,3 mm. Sonrisa por encima de +3 mm. Triste y neutral separados al menos 2 mm |
| A3 | Sin bloque de color uniforme en los 6 primeros planos |
| A4 | Reflejo visible en al menos 5 de 6 primeros planos |
| A5 | Cuello y mejilla en sombra de la piel más oscura: 8 de 255 o más |
| A6 | Media de 7,4 a 7,8 cabezas en hombres y ningún jugador habitual por encima de 8,3 |
| A7 | IMC de jugadores nuevos: 23,3 ± 0,7 de media en hombres y 21,8 ± 0,7 en mujeres |
| A8 | Al menos 4 posturas distintas entre 12 jugadores de pie |
| M1 | Menos del 0,05 % de puntos del pantalón dentro del calzado |
| M2–M9, B1–B6 | Comprobación visual ampliada, imagen de antes y de después |
| Todos | `SF1`/`SF2` sin cambios; penetración de tela < 0,05 %; tiempo ≤ 1,35 ×; pruebas correctas |

## 6. Riesgos

| Riesgo | Medida |
|---|---|
| Al abrir los párpados se ve el borde del globo ocular | Repartir entre párpado superior e inferior y revisar de perfil |
| Las posturas nuevas llevan las manos dentro de la ropa | Medir penetración por postura; se retira la postura que no cumpla |
| Versiones anteriores del programa no leen `SF6` | Indicarlo en el README; `SF3`, `SF4` y `SF5` se siguen leyendo |
| Más luz en sombras resta volumen a la piel clara | El suelo de luz depende de la claridad de la piel |

## 7. Decisiones tomadas

El encargo es aplicar todas las mejoras. Las preguntas abiertas de la revisión se
resuelven así, con la opción que respeta las reglas del punto 2:

1. Orden: prioridad alta, después media y baja.
2. Peso de futbolista: solo en jugadores nuevos (`SF6`).
3. Ojos y comisuras: en todas las caras `SF3` a `SF6`, porque afectan a la imagen
   y no a la identidad.
4. No se hace ningún commit sin petición expresa.

## 8. Seguimiento

| Paso | Estado | Resultado |
|---|---|---|
| 1. Rostro en reposo | Hecho | «Neutral»: abertura de 8,80 ± 0,48 mm y comisuras a −0,22 mm. Sonrisa +4,56 mm; triste −3,88 mm. Con la expresión habitual, 1 de 90 por debajo de 6,1 mm |
| 2. Cejas | Hecho | Sin bloque de color en los 6 primeros planos; se distinguen los pelos y la piel entre ellos |
| 3. Mirada | Hecho | Reflejo visible en 5 de 6 primeros planos. En el sexto, con el ceño fruncido, el párpado y la sombra de la ceja lo tapan casi por completo |
| 4. Piel | Hecho | Pieles más oscuras: cuello 32 y 33 de 255, mejilla en sombra 17 y 25. Sin rejilla bajo el flequillo; granos con relieve. La «muesca» de la mandíbula, vista a 1800 px, es la sombra propia del hueso |
| 5. Cabello, barba y dientes | Hecho | Trenzas apoyadas en el cráneo, reflejo con el color del pelo, esmalte neutro y boca sin hueco negro |
| 6. Proporción y complexión | Hecho | 120 jugadores. Hombres: 7,58 ± 0,24 cabezas (máximo 8,21) e IMC 23,25 ± 1,65. Mujeres: 7,57 ± 0,24 (máximo 8,13) e IMC 21,56 ± 1,81. El IMC se calcula con el volumen de la malla y 1 000 kg/m³ |
| 7. Postura y manos | Hecho | 5 formas de estar de pie: brazos sueltos, una mano en la cadera, las dos, manos a la espalda y manos juntas delante. No se incluyen los brazos cruzados. Separación de pies propia |
| 8. Ropa | Hecho | Calzado a través del pantalón: 0 de 189 960 puntos. Tela dentro del cuerpo: 269 de 1 049 564 (0,0256 %). Bolsillos, bragueta y cinturilla dibujados; la camiseta tapa la mayor parte |
| 9. Fondo y gafas | Hecho | Desenfoque propio por lugar: en el estadio se reconocen focos, vallas y césped. Reflejo visible en los cristales |
| 10. Cierre | Hecho | 41 pruebas correctas y 0 fallos, `clippy` sin avisos, 13 imágenes del README regeneradas (jugador de muestra: semilla 4031) y README actualizado. Sin datos ni licencias nuevos |

### Comprobaciones generales

| Criterio | Límite | Resultado |
|---|---|---|
| Códigos `SF1`/`SF2` | 0 píxeles distintos | 0 en 150 imágenes |
| 12 retratos de 400 px, con arranque | ≤ 1,35 × | 1,04 s → 1,24 s: 1,19 × |
| 12 cuerpos con equipación | ≤ 1,35 × | 3,51 s → 4,01 s: 1,14 × |
| 12 cuerpos con ropa de calle | ≤ 1,35 × | 4,50 s → 4,94 s: 1,10 × |

Tiempos frente a `main` (`5a6a101`), antes de los dos planes: el menor de tres
repeticiones.

### Defectos conocidos

- Trazos naranjas muy finos en el borde del labio inferior, visibles al 800 %.
- Venas del antebrazo algo marcadas a 2 000 px.
- Una esquina oscura en un diente superior con la boca entreabierta, en una cara.
- Los jugadores muy pesados con códigos `SF3` o `SF4` conservan su peso, por la
  decisión 2 del punto 7.

## 9. Referencias

1. Rana et al., *International Ophthalmology* 43 (2023), tabla 1:
   <https://pmc.ncbi.nlm.nih.gov/articles/PMC10371930>.
2. Petri et al., *Sports* 12(3):69 (2024), tabla 1:
   <https://pmc.ncbi.nlm.nih.gov/articles/PMC10975034>.
3. Gordon et al., *2012 Anthropometric Survey of U.S. Army Personnel* (ANSUR II),
   NATICK/TR-15/007 (2014), y sus tablas públicas:
   <https://tools.openlab.psu.edu/publicData/ANSURII-TR15-007.pdf>.
4. Chiang et al., *A Practical and Controllable Hair and Fur Model for Production
   Path Tracing*, Computer Graphics Forum 35 (2016).
5. [`plan-ultrarrealismo.md`](plan-ultrarrealismo.md) y [`plan-cuerpo.md`](plan-cuerpo.md).
