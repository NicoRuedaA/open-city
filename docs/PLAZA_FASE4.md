# Plaza realista, fase 4: mobiliario y luz

Fase 4, la última, de [PLAN_PLAZA_REALISTA.md](PLAN_PLAZA_REALISTA.md): farolas, marquesinas,
papeleras, terrazas, quiosco y la luz de la escena.

## Fotos consultadas

Todas de Wikimedia Commons. Solo se han mirado; ninguna se copia ni se distribuye.

| Foto | Para qué |
| :--- | :--- |
| Vista plaça d'Espanya III | Marquesina: banda azul marino, planos, horarios y tótem |
| Vista plaça d'Espanya IV | Papelera negra de listones con tapa abombada |
| Mercat (18) y Palma de Mallorca, Plaça d'Espanya | Mástiles grises altos con parejas de focos y banderolas |
| Arxiduc (28) | Sillas de aluminio con asiento negro trenzado |

## Qué ha cambiado

| Pieza | Antes | Ahora |
| :--- | :--- | :--- |
| Marquesinas | Banda morada con letra de píxeles pegada encima del modelo | El modelo de Nico a la vista, con el nombre de la parada, plano, horario, carteles y tótem legibles |
| Mástiles de focos | Palo con bolas | 11 m, con base, trampilla, seis focos orientados y banderolas en algunos |
| Papeleras | Cilindro verde | Negras, de listones, con tapa y cenicero |
| Terrazas | Sillas de dos tablas y un cono por sombrilla | Sillas apilables, mesa de pie y sombrilla de lona con varillas; cuatro sillas bajo cada sombrilla |
| Quiosco | Cajas con el rótulo tapado por el tejado | Cuarterones, mostrador, estantes, luz, toldo a rayas y reloj con agujas |
| Bolardos | Cilindro con una bola | Fundición torneada con banda clara |
| Maceteros | Cilindro con una rueda suelta | Cuenco con borde vuelto y cuatro ruedas |

Los modelos de Nico (marquesina, farola, banco y reloj) se quedan como estaban. Los planos, horas y
lemas de los carteles son inventados y no llevan marcas.

## Luz

- El sol sube de 12 500 a 15 500 lux y el cielo baja un 20 %: las fachadas al sol destacan más.
- La luz que rebota en el suelo estaba a la mitad de lo que corresponde a un pavimento claro al
  sol. Al corregirla, las paredes en sombra se ven más cálidas y no se oscurecen.
- Un 6 % más de color, para compensar lo que apaga el revelado de la imagen.

## Transitable

La colisión de cada terraza sigue ahora la mesa y cada silla, no un bloque entero. La sombrilla deja
más de 2 m libres por debajo.

## Comprobado (2026-12-22)

| Prueba | Cómo se repite | Resultado |
| :--- | :--- | :--- |
| Rodear el monumento | `OC_PRUEBA=paseo` | Llega a los 17 puntos |
| Andar por las calles | `OC_PRUEBA=paseo OC_PRUEBA_CALLES=1` | Llega a los 18 puntos |
| Romper el mobiliario | `OC_PRUEBA=explosion OC_PRUEBA_CLASES=Bin,Furniture,Lamp,Shelter,Bollard,Planter,Bench` | Todo se rompe en trozos, salvo el mástil, que cae entero |
| Tests | `cargo test --release --workspace` | 182 pasan y 11 fallan: los mismos 11 de antes |

### Fluidez

RTX 4060, `OC_PRUEBA=1` en 4K (`OC_BENCH_RES=3840x2160`), cuatro pasadas de cada versión, alternadas,
con el equipo retransmitiendo la pantalla. El antes es la fase 3. Se listan todas las pasadas.

| Medida | Antes | Ahora |
| :--- | :--- | :--- |
| Plaza intacta, fps | 90,6 / 92,5 / 87,6 / 95,0 | 92,5 / 90,4 / 89,7 / 88,7 |
| Derribo, media de fps | 71,8 / 72,3 / 44,3 / 72,9 | 71,4 / 68,1 / 71,9 / 72,8 |
| Derribo, segundo más lento, fps | 57,7 / 58,4 / 4,5 / 60,5 | 58,7 / 29,9 / 58,8 / 58,7 |
| Derribo, fotogramas de más de 33 ms | 0 / 0 / 62 / 0 | 0 / 13 / 2 / 0 |

La fase 4 cuesta alrededor de un 1 % con la plaza intacta, menos de lo que varía una pasada a otra.
Una pasada de cada versión tuvo tirones de más de 100 ms. Como salen en las dos, no parecen cosa de
esta fase, pero la causa no está confirmada.

Estas cifras no se comparan con las de la fase 3 (unos 78 fps con el mismo programa): el equipo
estaba entonces más cargado.

**Pendiente:** el mínimo del plan (60 fps en el segundo más lento y nada por encima de 33 ms) no se
cumple de forma fiable: las pasadas buenas se quedan en 58-60 fps. Falta medirlo sin retransmisión.

## Lo que sigue desentonando

- Los coches, salvo el taxi y el autobús, son bloques sencillos. El plan no los incluía.
- Los edificios de fuera de la plaza siguen siendo cajas blancas; se ven al fondo de las avenidas.
