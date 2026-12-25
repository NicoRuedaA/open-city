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
