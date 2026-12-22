# Tirones (frame pacing): causas atacadas y pendientes

Sesión libre de referencia (log de Nico, 2026-12-20): media alta pero
p99 y fotogramas >33,3 ms malos; el problema es el pacing, no la media.
Sin medición propia: lo mide Nico jugando con `tools/rendimiento.sh`.

## Corregido (2026-12-20)

- **Espiral de pasos fijos**: `Time<Virtual>` con el `max_delta` por
  defecto (250 ms) recuperaba un fotograma de ~144 ms ejecutando ~9
  pasos fijos (Avian + Tnua + tráfico + sim) en el siguiente. Capado a
  50 ms en `city_app/src/main.rs`: como mucho 3-4 pasos; bajo un tirón
  mayor el juego va un instante a cámara lenta.
- **Streaming sin presupuesto**: al cruzar un borde de chunk se cargaban
  todas las parcelas pedidas en el mismo fotograma (manifiesto síncrono
  + 5 escenas GLB por parcela). Cola con máximo 2 cargas y 2 descargas
  por fotograma, cercanas primero (`city_app/src/parcel.rs`).
- **LOD de parcela sin histéresis**: en el umbral de 60/150 m la capa
  visible alternaba cada fotograma. Banda de 4 m
  (`city_stream/src/lod.rs`, `select_parcel_layers`).
- **Barridos completos por fotograma**: `sync_struct_active_*` recorría
  todas las mallas/colisionadores estructurales cada fotograma; ahora
  solo cuando cambia la huella de colapsados o entra una entidad nueva.
  `update_room_visibility` rehacía BFS y asignaciones por parcela cada
  fotograma; ahora cachea por firma (habitación de cámara, puertas,
  brecha, censo). `update_streaming` solo recomputa chunks si el
  observador se movió >= 1 m. `sync_world_state` (peatones) ya no
  construye un `BTreeSet` por parcela y fotograma.
- **Rocketbox en grupo**: instanciar/configurar escenas y cambiar de LOD
  no tenía presupuesto (arranque: toda la multitud a la vez; umbral de
  LOD: todos a la vez). Máximos por fotograma: 6 escenas, 4
  configuraciones (clonan materiales de tinte), 2 cambios de LOD.
- **Escombros en cascada**: hasta 600 cuerpos rígidos creados en un
  fotograma. Presupuesto de 192 fragmentos/fotograma; los nodos que no
  caben siguen crujiendo y se rompen después, mismo total
  (`city_physics/src/debris.rs`).
- **HUD/minimapa**: asignar a un `Mut<Node>` marca cambiado y fuerza
  relayout UI aunque el valor sea el mismo; escrituras guardadas por
  igualdad y `Vec` de puntos reutilizado.
- **Tráfico**: obstáculos repartidos por zona (distrito/plaza) con
  margen, buffers de `step` reutilizados (64 Hz x 2 simulaciones).
- Menor: `apply_explosions` recolectaba marcas cada fotograma sin
  explosión; lecturas de entorno por fotograma cacheadas
  (captura, Rocketbox).

## No tocado, y por qué

- **`max_collapses_per_tick`** sigue sin fijar en `budgets.toml`:
  pendiente de aprobación de Nico (documento 03 §5.3). Es el cap
  natural de la cascada estructural; el presupuesto de escombros de
  arriba amortigua su efecto visual/físico sin decidir ese valor.
- **Compilación de shaders/pipelines**: Bevy 0.20 compila pipelines de
  forma asíncrona por defecto; no hay evidencia de compilación síncrona
  en caliente. Un warmup con materiales ocultos no compila nada (no se
  dibujan) y uno visible alteraría la escena: no se hace sin evidencia
  en un log de que un material nuevo coincide con el tirón.
- **Subida a GPU de GLB/KTX2**: la carga es asíncrona (AssetServer),
  pero la preparación de mallas/texturas al terminar cada GLB cae en el
  hilo de render de golpe. El presupuesto de streaming reparte las
  parcelas; repartir dentro de una parcela (capas una a una) cambiaría
  el contrato de carga y puede dejar huecos visibles: pendiente de
  evidencia de que el tirón coincide con fin de carga.
- **Testigos por explosión**: un `Disturbance` por nodo dañado, cada uno
  con todos los ojos, al hilo de navegación. Fusionarlos cambiaría
  cuántos eventos suben la alerta (gameplay); el trabajo va en otro hilo
  y solo compite por CPU. Sin tocar.
- **Tinte Rocketbox**: cada cambio de LOD vuelve a clonar los materiales
  de tinte (assets nuevos que quedan residentes). Cachearlos por avatar
  exige mapear mallas entre LOD con distinto número de piezas; el
  presupuesto de cambios de LOD amortigua el coste. Pendiente si el
  crecimiento de assets se nota en sesiones largas.
- **Física Avian**: sin cap propio de substeps tocado; el cap de
  `max_delta` ya limita los pasos por fotograma. Cambiar el timestep
  fijo (64 Hz) afectaría a Tnua/tráfico/sim a la vez.

## Destrucción: antes y después (2026-12-22)

Escena `OC_PRUEBA=1`, 1920×1080, M1 Pro, 60 s de espera. «Antes» es el commit
`9131b7f`. En la versión final caen 823 piezas en la misma prueba; antes, 324.

| | Antes | Después |
|:--|--:|--:|
| Plaza intacta | 11,0 fps | 22,4 fps |
| Durante el derribo | 6,3 fps | 11,2 fps |
| Espera con 5 estrellas | 5,5 fps | 19,4 fps |
| Peor fotograma del derribo | 502 ms | 157 ms |
| Peor fotograma de la espera | 206 ms | 122 ms |
| Escombros despiertos al acabar la espera | 1.744 | 75 |
| Luz → rotura | 1-12 fotogramas | 0 (15 de 16 impactos; el otro no rompió ningún paño cercano) |

Causas, por orden de peso:
- **Miles de mallas pequeñas recorridas por cada cascada de sombra.** Ni la
  resolución del mapa ni los triángulos influían. Las piezas intactas
  (`batch.rs`) y los escombros quietos (`pile.rs`) se dibujan unidos.
- **Detección continua de Avian en cada trozo:** 23 de los 44 ms del paso. El
  suelo es un semiespacio y no la necesita.
- **Pilas que no se dormían** por unos pocos trozos vibrando.

- **Trozos parados que seguían despiertos:** 2.143 de 2.762 iban a menos de
  0,15 m/s. Con más de `max_awake` despiertos, los parados se fijan a los 0,8 s.
- **Detección continua en muebles y objetos rotos:** hasta 18 ms en un fotograma.

Misma escena en la RTX 4060, versión definitiva (espera de 20 s; el «antes»,
de 60 s):

| | Antes | Después |
|:--|--:|--:|
| Plaza intacta | 251,3 fps | 226,3 fps |
| Durante el derribo | 42,3 fps | 79,2 fps |
| Segundo más lento del derribo | 29,0 fps | 61,3 fps |
| Peor fotograma del derribo | 49 ms | 28 ms |
| Fotogramas de más de 33 ms en el derribo | 55 | 0 |
| Pasos de física por fotograma en el derribo | 1,51 | 0,81 |
| Espera con 5 estrellas | 68,1 fps | 164,6 fps |
| Peor fotograma de la espera | 33 ms | 15 ms |
| Trozos activos tras la espera | 1.432 | 40 |
| Piezas caídas | 324 | 843 |

Topes: 400 activos (`max_awake`) y 1.500 en total (`max_total`). El total es
estricto: lo que sobra encoge y se hunde (`trim_debris`), primero lo quieto,
fuera de cámara, pequeño y viejo. El de activos no lo es: fijar un trozo en
plena caída lo dejaría flotando, y durante el derribo hay hasta 1.560. Con
3.000 en total la pila es más densa y el derribo va a 66,5 fps.

En el M1 Pro no se alcanzan los 60 fps. Todos los ajustes están en
`city_app::config::DestructionConfig`.

