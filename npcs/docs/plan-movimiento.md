# Mejora general: aspecto, movimiento y modelos para juegos

**Dónde:** rama `feat/mejoras-visuales-2`, creada desde `bb758e1`. Hecho el 28-12-2026 y unido a `main` ese mismo día.

## Qué entró en `main`

Mientras se hacía, `main` recibió la revisión de `docs/plan-fotorrealismo.md`, que arregla casi los mismos defectos de aspecto. Para no corregirlos dos veces:

- **Entró:** el exportador (`crates/figure-export` y `face-app export`), sus ocho movimientos (`Motion`, en `body-core/src/clips.rs`), sus diez gestos (`FaceMove`, en `face-core/src/gestures.rs`) y la sombra del pelo en las cabezas rapadas.
- **No entró, porque `main` ya lo resuelve a su manera:** tono y relieve de la piel, ojos y dientes en piel oscura, raya del pelo, barba y arrugas de la ropa. Está en el historial, en la rama de este plan.
- **Ajustes al unirlo:** el exportador conserva la piel del escote en los cuellos abiertos, y reparte los huesos de las axilas en siete pasadas en vez de tres, porque la tela nueva es más fina.
- **Quedan dos juegos de movimientos:** los de los modelos exportados y los de las fotos y películas (`BodyGenerator::motion` y `Muscles`).

## Qué se revisó y qué faltaba

| Faceta | Situación de partida | Resultado en la rama |
|---|---|---|
| Piel | Clara con aspecto de porcelana; oscura, gris y mate | Más cálidas y con relieve; mismo tono en cara y cuerpo |
| Ojos y dientes | Demasiado luminosos en piel oscura | Ajustados al tono de piel |
| Pelo y barba | Raya oscura como una grieta; barba como fieltro | Raya de piel con pelos cortos; barba con mechones |
| Ropa | Lisa en codos, rodillas y cintura | Arrugas donde se dobla |
| Esqueleto | 64 articulaciones, sin movimientos | 70 huesos con nombre en los modelos exportados |
| Animación | Solo posturas fijas | Ocho movimientos con carácter propio por persona |
| Cara | Solo expresiones fijas | Diez gestos regulables, con parpadeo y boca que se abre |
| Modelos | Dependían de una herramienta de otro proyecto | Orden `face-app export`, un GLB completo por persona |

## Decisiones

- El aspecto nuevo solo afecta a los códigos con rasgos continuos; `SF1` y `SF2` no cambian.
- `Rig` conserva sus articulaciones y su orden, porque lo usa Open City. Los huesos añadidos solo existen en el modelo exportado.
- La línea entre los labios se decide por distancia sobre la piel, no por altura: con la boca cerrada los labios se solapan.
- Los párpados se emparejan por posición horizontal. Alrededor del lagrimal queda hasta 1 mm sin cerrar, tapado por la piel.
- Lo que queda bajo la ropa no se exporta, y lo que asoma en los bordes se hunde hasta 18 mm.

## Límites conocidos

- Una falda puede atravesar el bajo de la camiseta en cuclillas profundas.
- La americana `tailored-blazer` presenta bordes irregulares en cuerpos anchos; ya ocurría en los retratos.
- Las puntas del pelo largo siguen algo pajizas.
- Un solo nivel de detalle por archivo; `--quality` elige cuál.

## Ampliación con mejoras de personas-3d (29-12-2026)

**Origen:** [personas-3d](https://github.com/Cdevida/personas-3d), de Cdevida, derivado de este generador en `9d8b538`. Su `LICENSE-GPL-2.0.txt` cubre `NPC/Taller/fabrica` y `NPC/generador.patch`, de donde sale esta primera parte.

| Mejora | Aquí | Diferencia con el original |
|---|---|---|
| Movimientos capturados de Microsoft Rocketbox (MIT) | 31 movimientos nuevos (`body-core/src/clips/captures.rs`, `data/captures.bin`) | Adaptados al esqueleto y a las proporciones de cada persona, con los pies recalculados; el original usa el esqueleto de Rocketbox |
| Gestos de la cara | 9 nuevos en `FaceMove`, 19 en total | La mirada gira con los huesos de los ojos; el gesto solo mueve los párpados |
| Tres niveles de detalle | `Quality::Far`, de 7 000 a 9 000 triángulos (hasta 11 500 con gafas de alambre) | Mismo esqueleto, gestos y movimientos en los tres |
| Cejas pintadas en la piel | `figure-export/src/brows.rs` | Sustituyen a las tiras, que se veían como puntos |
| Brillo de ojos, labios y dientes | `mesh.frag`, solo al pintar texturas (`BAKE`) | Los retratos no cambian |

Decisiones:

- Un modelo lleva por defecto los ocho movimientos de siempre (`Motion::USUAL`); los capturados se piden con `--motions`, porque todos juntos añaden unos 4 MB.
- Los gestos se guardan solo en los puntos que se mueven (accesores `sparse` de glTF 2.0): hay 19 en vez de 10 y el archivo no crece.
- Las manos capturadas se apartan de la cabeza cuando la cara es más ancha que la de quien se grabó.
- La piel del cuello y del escote que tapa la ropa se quita o se hunde: al inclinar mucho la cabeza atravesaba la prenda.

No se ha traído:

- La menor asimetría de los gestos (×0,04): cambiaría los retratos.
- `Cerebro`, `Entorno`, `Visor` y `Encargos`: usan modelos ya terminados o miden el trabajo; no generan personas.

### Segunda parte: objetos, transiciones, acción y pelo con volumen (29-12-2026)

**Origen:** las carpetas `NPC/Accion`, `NPC/Cuerpo` y `NPC/Taller/pelo` de personas-3d, commit `d62ec86`. No declaran licencia; la persona responsable de este proyecto ha indicado que dispone de las necesarias. **Falta añadir su texto a `LICENSE-CAPTURES.txt` antes de publicar.**

| Mejora | Aquí | Diferencia con el original |
|---|---|---|
| 5 movimientos con un objeto en la mano | `body-core/src/props.rs`, `clips/holding.rs`, `figure-export/src/things.rs` | Los dedos se cierran según la mano de cada persona: menos de 2 mm dentro del objeto y al menos tres dedos a menos de 2 mm |
| 6 transiciones de ritmo | Nodo `Figure` con el recorrido; `extras.travels`, `speeds`, `from` y `to` | El avance se guarda en cada instante, no como una sola velocidad |
| 55 movimientos de acción | `tools/read_actions.py`, `captures.bin` (formato `SFCAPT02`) | Para cualquier persona, no para cuatro; con la toma de una mujer y la de un hombre |
| Pelo en mechones cerrados | `figure-export/src/locks.rs`, `--hair-shape locks` | Siguen los pelos de cada corte generado, no cuatro recetas |

Decisiones:

- Los 45 movimientos de pelea, caída y armas son solo para mayores de edad (18 años): `--motions all` los omite en menores y `Exporter::model` da error si se piden.
- Los obstáculos (valla, muro, plataforma) y la otra persona van como datos en `extras`; los pone el juego.
- Las tiras siguen siendo el pelo por defecto. Con `locks`, las trenzas, los rizos y el pelo de menos de 3,5 cm conservan las tiras: un mechón enderezaba los rizos y, en pelo corto, parecía una hoja.
- Bajo un sombrero o una gorra, los mechones quedan planos y hundidos.
- El casquete semitransparente del original no se ha traído: la textura de la piel ya oscurece el cuero cabelludo.

Límites:

- Las grabaciones de Carnegie Mellon se pueden incluir en productos que se venden, pero no revender directamente, ni convertidas ([condiciones](http://mocap.cs.cmu.edu)).
- El pelo no se mueve por su cuenta.
- En `game` y `far` asoman algunas tiras de pelo por el lateral de gorras y sombreros, también con el pelo por defecto.
- Las esposas no llevan cadena y la manga larga las tapa en parte.
- Revisado en Blender y con el validador glTF; sin probar en un motor de juego.

### Tercera parte: retoques de la cara a mano (29-12-2026)

**Origen:** `Retoque`, en `NPC/generador.patch` de personas-3d (GPL-2.0), commit `d62ec86`. Allí se guarda en memoria, por semilla; aquí va en el código de la persona, como 21 opciones nuevas al final de `Extra`.

| Opción | Efecto | Valores |
|---|---|---|
| `Extra::Average` | Quita parte de lo que el azar aparta la cara de la media | 0 a 100 % |
| `Extra::EyeSize` | Agranda el ojo entero, con párpados y pestañas | 0 a 40 % |
| `Extra::measures()` | Fija 19 medidas: cara, mandíbula, mentón, ojos, cejas, nariz, boca y orejas | De −1,9 a 1,9 desviaciones típicas, en pasos de 0,1 |

Decisiones:

- Con las opciones a cero, el código y la cara no cambian. Las personas generadas al azar no llevan ninguna.
- Una medida elegida queda donde se pide; el margen de ±0,3 de las etiquetas la desviaba hasta 0,76.
- El ojo sigue siendo una esfera y crece hacia fuera y hacia delante la mitad. Con la transición del original, de 18 a 34 mm, quedaba un borde junto a la nariz.
- La menor asimetría de los gestos sigue fuera.
