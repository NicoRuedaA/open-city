# Aspecto de la imagen

Luz, cielo y efectos de cámara están en `crates/city_app/src/look.rs`. El modelo es el vídeo que pasó
Nico el 2026-12-24 (de colores planos a acabado de gran producción).

| Qué | Cómo | Apagar para comparar |
| :--- | :--- | :--- |
| Luz de tarde | Sol a 24° del suroeste y cielo `table_mountain_1_puresky`, estirado para que su sol coincida | — |
| Contraste | Curva suave en el revelado, no el ajuste `contrast` del motor (deja manchas) | — |
| Sombras finas | `ContactShadows` | `OC_CONTACTO=0` |
| Desenfoque de movimiento | `MotionBlur`, poco a pie y más conduciendo | `OC_DESENFOQUE=0` |
| Reflejos | `ScreenSpaceReflections` con nuestro cálculo (`reflections.wesl`) | `OC_REFLEJOS=0` |
| Luz de cada rincón | Calculada antes, por distritos (`light_bake.rs`, `skylight.rs`) | `OC_LUZ=0` |
| Desgaste | Junta, brillo desigual y suciedad en los modelos de cualquier ciudad (`weathered.rs`) | `OC_DESGASTE=0` |

## Luz de cada rincón

El motor da la misma luz de cielo a una plaza que al fondo de un arco. Aquí cada distrito lleva una rejilla, un
punto cada 2 m, con el cielo que de verdad se ve desde ahí y el sol que rebota en lo de alrededor, con su color.

- **Se calcula sola mientras se juega** (`bake_nearby`), distrito a distrito y empezando por el más cercano: unos 50 s
  cada uno, con la cuarta parte del procesador. Queda en `ciudades/<ciudad>/generated/luz/`, que no va al
  repositorio: las cinco ciudades ocupan 1 GB. Hasta que está, se ve como siempre.
- **Se repite sola cuando la ciudad cambia después**: un fichero que empieza por `d<x>_<z>` cuenta para ese distrito y
  sus vecinos; los demás, para todos. Si cambia la dirección del sol (`TO_SUN`) hay que borrar la carpeta a mano.
- Da igual la hora a la que se calcule: siempre usa el sol de un día despejado (`Noon`). Con un edificio roto cerca no
  se calcula, para no guardar la luz de un derribo.
- En las mediciones y las capturas no se calcula nada; `OC_HORNEAR=jugando` lo activa también ahí. `OC_HORNEAR=1`
  monta la ciudad entera, la calcula de una vez y sale.
- Las casas pintadas por programa (las de El Burgo de Osma) cuentan con un color medio.
- La tarjeta gráfica tiene dos versiones de cada dibujo, con rejillas de luz y sin ellas. Para que no las prepare
  otra vez a media partida (faltaban paredes unos segundos), siempre hay una rejilla de un milímetro y sin luz
  delante de la cámara (`keep_anchor`).
- Sigue a la hora y a las nubes. De noche queda solo la parte del cielo: la luna no rebota.
- El ojo se acostumbra a la sombra y la cámara del juego no, así que las sombras cerradas se aclaran un poco (`EYE`).
- **No se entera de los derribos**: donde cae un edificio queda la luz que había.
- Lo que está dentro de un coche o a menos de 2 m de una esquina no tiene más detalle que ese: de eso se ocupa la
  sombra de contacto.

## Desgaste

`Kind::of` reconoce de qué es una pieza por el nombre de su material (`ladrillo`, `teja`, `piedra`, `sillar`,
`revoco`, `fachada`, `losa`, `asfalto`…). No usa texturas nuevas: el dibujo se calcula en metros del mundo. Un modelo
con otros nombres se queda como venía, y los materiales pintados por programa (`painted.rs`) también.

Todos los materiales van en las tablas compartidas del motor (`bindless`). Con uno suelto por material, Murcia perdía
3 ms por fotograma. En `weathered.wesl` la textura del suelo se pide por su número: si se pasa como parámetro a una
función, el controlador de NVIDIA (615.78) tarda más de un minuto en prepararla y el juego no llega a pintar.

## Lo que cuestan la luz y el desgaste

Medido el 2026-12-29 a 1920 × 1080, al menos dos veces cada uno, alternando con la versión de antes:

| Ciudad | Fotograma normal, antes | Después |
| :--- | :--- | :--- |
| Murcia | 14,7 ms | 15,1–15,4 ms |
| Feria | 8,7 ms | 9,2–9,3 ms |
| Santander | 10,0–13,7 ms | 10,1–10,5 ms |
| Palma | 19,6–19,9 ms | 19,6–22,5 ms |

## Comparar antes y después

`tools/comparar/comparar.py` saca las mismas vistas con dos versiones del juego y hace una página para pasar de una a
otra, con la foto de verdad debajo si la hay. Las vistas están en `tools/comparar/vistas.json`.

## Noche y lluvia

`city_app/src/weather.rs` decide la hora y cuándo llueve; `city_render/src/weather.rs` lo pinta.

| Qué | Cómo |
| :--- | :--- |
| Hora | Un segundo es un minuto del juego. Anochece de 20:15 a 21:30 y amanece de 6:00 a 7:15 |
| Cielo | Estrellas, luna y nubes (`sky.wesl`) encima del cielo de día, que se apaga |
| Farolas | Una luz por farola, sin sombras. Tumbadas, se apagan. El barrio oeste tiene ahora las suyas |
| Ventanas | Unas casas encendidas y otras no (`glass.wesl`); las de los bloques lejanos y del barrio oeste, a oscuras |
| Faros | Alumbran el coche del jugador y los 9 más cercanos con conductor |
| Lluvia | Ratos secos de 5 a 9 minutos y chaparrones de 2,5 a 4 |
| Suelo mojado | Más oscuro y pulido, para que lo recojan los reflejos, y con charcos. Agarra un 18 % menos |

Para probar: `OC_HORA=22.5` empieza a esa hora; `OC_LLUVIA=1` llueve siempre y `0`, nunca.

## Combate de aura

En la explanada, junto a donde empieza el jugador. `city_app/src/aura.rs` lleva los turnos, los puntos, el corro
y el marcador (decisión 2.40); `city_render/src/aura.wesl` pinta las llamaradas y las ondas del suelo.

| Qué | Cómo |
| :--- | :--- |
| Asalto | 44 s: once actos de 4 s, a 120 golpes por minuto. Se turnan, acaban bailando a la vez y gana quien más aura junte |
| Puntos | En cada golpe, quien baila gana 67, 134, 335 o 670; una de cada nueve veces, 6700 |
| Bailes | Los lleva el reloj del combate, no el de cada animación: así van a la vez los dos, la música y los números |
| Música | Hecha en `sound.rs`. Se oye al acercarse |
| Daño | Los dos lo reciben como cualquiera de la plaza. El combate se para si uno huye o cae, y sigue cuando vuelven |
| Marcador | A menos de 16 m, a pie, sin policía detrás y sin encargo en marcha |

Para probar: `OC_AURA=0` lo quita y `OC_AURA_DESDE=36` empieza por ese segundo del asalto.

Coste a pie, mirándolo (RTX 4060, 1920 × 1080, fotograma medio de dos partidas de 22 s): de 14,7 a 15,4 ms.

## Alcanzados por una explosión

A quien mata una explosión le quedan la ropa y la piel negras de hollín, con llamas un instante y humo durante
cinco segundos (`gameplay/protagonista/src/charred.rs`). Vale para cualquiera de la calle, también para los del combate de
aura, a los que además se les apaga el aura en el acto. Al levantarse o volver como otra persona, salen limpios.

## Andar por dentro de las casas

- Si el protagonista está en el suelo lo dice la física (`city_physics::character::on_ground`), no su velocidad
  vertical: así corre también por las escaleras. Antes se quedaba con la postura de salto.
- Los edificios de relleno de la plaza son macizos y no pueden pisar una casa en la que se entra. El de la segunda
  fila sur llenaba por dentro las dos del frente; ahora ocupa solo el hueco entre ellas. Los rellenos 1 y 4 aún
  pisan `d1_0_m12_01`.
- En las dos plantas que se pisan, las ventanas de las fachadas de detalle dejan ver la calle (generador v18). En
  las de arriba, y en los edificios sin hueco en el muro, son porticones cerrados.
- El salón del primer piso de `d1_0_m05_14` está amueblado (`UPSTAIRS`, en `city_render/src/polyhaven.rs`) con los
  mismos modelos que la planta baja, así que no gasta más memoria de texturas. Sus muebles caen si se cae el suelo.

## Cristales por los que se ve

Lunas de coche, ventanas, escaparates de la panadería y trozos rotos usan el material de
`city_render/src/clear_glass.rs`, que se pone solo a todo lo transparente y pulido. Con el del motor, la sombra
ambiental hacía que cada cristal reflejara el cielo con la forma de lo que tenía detrás: el suelo de la plaza se
veía blanco desde la panadería.

Al romperse, el cristal sigue siendo transparente, también cuando los trozos quietos se unen en una sola malla
(`pile.rs`).

Una luna de escaparate que atropella un coche se rompe cuando llega el morro, no antes: `ram_props`
(`gameplay/protagonista/src/blast.rs`) le quita el choque con antelación, para que no lo pare, y `GivingWay` cuenta lo que falta.
Se rompe en trozos de borde claro —de frente, el canto no se ve—, esquirlas y el marco en perfiles sueltos
(`frame_bars`).

## Misil

La llama es un chorro de luz con la misma malla que el nitro (`boost::jet_mesh`) y otra forma y color (`exhaust`, en
`weapon.rs`). La estela de humo sale a tanto por metro (`TRAIL_STEP_M`), así no se abre ni a cámara lenta ni con
pocos fotogramas por segundo.

## Reglas

- Un suelo nuevo solo se moja si se apunta con `Wettable::note`; una bombilla nueva se enciende con `note_bulb`.
- Los reflejos solo ven lo que se pinta en el paso diferido. Un material propio nuevo necesita también
  `deferred_fragment_shader`, como `water.wesl`; si no, sale blanco.
- Solo se refleja lo que está en pantalla. Lo que queda fuera se rellena con el cielo.
- Si se mueve el sol (`TO_SUN`), hay que cambiar `SUN` en `tools/materials/import_polyhaven.py` y
  ejecutar `import_polyhaven.py cielo`.
- Al subir de versión de Bevy hay que rehacer `reflections.wesl` a partir de su `ssr.wesl`.

## Coste

Tiempo de la gráfica por fotograma (RTX 4060, 1920 × 1080), con `OC_PERF=1 OC_PERF_GPU=1`:

| Vista | Total | Reflejos | Desenfoque |
| :--- | :--- | :--- | :--- |
| Explanada, sin los efectos nuevos | 6,3 ms | — | — |
| Explanada | 7,1 ms | 1,4 ms | 0,3 ms |
| Estanque | 7,2 ms | 1,4 ms | 0,3 ms |
| Conduciendo | 5,3 ms | 0,7 ms | 0,3 ms |

La primera versión (dos rayos y 24 pasos en todo) costaba 4,2 ms en la explanada. Ahora los suelos llevan un
rayo y la búsqueda, 14 pasos. El total de fotograma no se ha medido en una ventana normal.

Fotograma completo, sin ventana, 1920 × 1080, RTX 4060 (2026-12-24), unos 12 s por medida:

| Escena | Antes de la noche y la lluvia (`a54c6f0`) | Después |
| :--- | :--- | :--- |
| Conduciendo, de día | 12,6 ms (p99 21,4) | 12,9 ms (p99 20,1) |
| A pie en la explanada, de día | 14,2 ms (p99 24,4) | 15,1 ms (p99 23,9) |
| Conduciendo, de noche y lloviendo | — | 14,3 y 15,2 ms (p99 21,0 y 20,9) |

El objetivo del proyecto (p99 ≤ 16,7 ms) no se cumple en ninguna de las dos versiones.

Con el conductor a la vista, los cristales nuevos y el primer piso amueblado (2026-12-25, dos medidas de unos 17 s por
escena): a pie, 15,0 y 15,4 ms (p99 17,3 y 20,1); conduciendo, 13,8 y 14,3 ms (p99 18,5 y 19,3). No se ha medido cuánto
pone cada cambio.

### Niveles de calidad

A pie en la explanada, 1920 × 1080, RTX 4060, sin ventana, unos 12 s por medida (2026-12-26). Hay varias pasadas y se
da la menos alterada por otros programas:

| Nivel | Fotograma medio | p99 | Gráfica | Qué quita |
| :--- | :--- | :--- | :--- | :--- |
| Alta | 15,7 ms | 19,8 ms | 7,2 ms | Nada; es la de siempre (antes de los ajustes: 15,7 ms) |
| Media | 11,8 ms | 18,4 ms | 4,8 ms | Reflejos y desenfoque; sombras del sol a 100 m |
| Baja | 9,1 ms | 12,0 ms | 3,2 ms | Además, sombras de contacto, oclusión y suavizado temporal; sombras del sol a 60 m y menos finas |

La resolución interna no se puede bajar: el paso final de Bevy 0.20 no amplía la imagen.
