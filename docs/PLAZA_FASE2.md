# Plaza realista, fase 2: monumento y jardín

Fase 2 de [PLAN_PLAZA_REALISTA.md](PLAN_PLAZA_REALISTA.md): setos, flores, árboles y palmeras. La
roca, la inscripción y el agua del monumento se hicieron en la [fase 0](PLAZA_FASE0.md).

## Fotos consultadas

Todas de Wikimedia Commons. Solo se han mirado; ninguna se copia ni se distribuye.

| Foto | Para qué |
| :--- | :--- |
| Vista plaça d'Espanya IV | Macizo de setos por detrás del monumento y bolas que asoman |
| PALMA de MALLORCA (AB) 012 y 013 | Mata plateada, seto verde con flor y remate de la tierra |
| Mercat, Palma, Illes Balears, Spain - panoramio, (10) y (18) | Frente abierto, hiedra al pie de la roca, alcorques y troncos de palmera |

La ortofoto PNOA confirma que el macizo rodea el monumento por el lado de la avenida.

## Diferencias encontradas y qué se ha hecho

| Zona | Antes | En las fotos | Ahora |
| :--- | :--- | :--- | :--- |
| Setos | Un tubo verde liso | Matas de hojas, plateadas y verdes, de altos distintos | Ramitas sobre un volumen, en cuatro especies; cada tramo se rompe |
| Forma del jardín | Cerrado por delante y abierto hacia la avenida | Al revés | Macizo profundo hacia la avenida y frente sur abierto hasta la barandilla |
| Flores | Bolas rojas y magenta | Flor entre las hojas | Matas floridas en el seto y parterre rojo con gramíneas al este |
| Pie de la roca | Tierra desnuda | Hiedra | Hiedra, más alta bajo la estatua de a pie |
| Ficus | Hoja grande y amarillenta | Hoja pequeña, ovalada y oscura | Hoja nueva |
| Plátanos | Bolas sobre un palo | Copa de hojas | Tronco con corteza, ramas y copa de hojas |
| Palmeras | Tronco liso y dátiles naranja vivo | Tronco oscuro y áspero | Tronco con relieve y colores apagados |
| Alcorques | Disco marrón | Tierra con cerco de chapa | Tierra con hojas caídas, cerco y, en algunos, hiedra |
| Maceteros | Un aro atravesado y una cúpula negra encima | - | Arreglados |

Los setos del parque y de la mediana usan lo mismo.

## Pasos abiertos

- Los setos del parque eran un bloque de 79 m sin salida. Ahora dejan un paso a mitad, donde ya
  cruzaban los peatones.
- Las mesas que cortaban el paseo alrededor del monumento pasan a la explanada, al sur. Se quita una.

## Comprobado (2026-12-22)

| Prueba | Cómo se repite | Resultado |
| :--- | :--- | :--- |
| Rodear el monumento | `OC_PRUEBA=paseo` | Llega a los 17 puntos, incluida la barandilla. Dos puntos del recorrido se han recolocado: uno caía dentro del agua y otro en un banco |
| Andar por las calles | `OC_PRUEBA=paseo OC_PRUEBA_CALLES=1` | Llega a los 18 puntos |
| Romper plantas | `OC_PRUEBA=explosion OC_PRUEBA_CLASES=Hedge,Planter,Tree` | Seto y macetero se rompen en trozos; el árbol cae |
| Romper la mediana | Lo mismo con `Hedge,Planter` y `OC_PRUEBA_CALLES=1` | Se rompen en trozos |
| Derribar el monumento | `OC_PRUEBA=monumento` | Cae entero, igual que en la fase 0 |
| Tests | `cargo test --release --workspace` | 178 pasan y 11 fallan: los mismos 11 de antes |

### Fluidez

RTX 4060, `OC_PRUEBA=1`, dos pasadas de cada versión, alternadas, con el equipo retransmitiendo la
pantalla. A 1920x1080 la plaza intacta sale a 166 fps en las dos versiones, quizá por un tope ajeno
al juego, así que se compara en 4K (`OC_BENCH_RES=3840x2160`):

| Escena en 4K | Antes | Ahora |
| :--- | :--- | :--- |
| Plaza intacta | 90,0 y 90,1 fps | 84,6 y 86,1 fps |
| Derribo, media | 48,6 y 52,0 fps | 45,3 y 51,5 fps |
| Derribo, segundo más lento | 31 y 38 fps | 33 y 37 fps |

El jardín cuesta alrededor de un 5 %. A 1920x1080, la primera pareja dio 53 fps de media en el
derribo en ambas versiones, con 30 (antes) y 39 fps (ahora) en el segundo más lento; la segunda se
descarta porque las dos versiones cayeron a la vez, sin causa identificada.

**Pendiente:** el mínimo del plan (60 fps en el segundo más lento y nada por encima de 33 ms) no se
cumple en el derribo, ni antes ni ahora. Falta medirlo sin retransmisión.
