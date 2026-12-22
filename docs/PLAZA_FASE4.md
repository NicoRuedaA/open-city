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
| Romper el mobiliario | `OC_PRUEBA=explosion OC_PRUEBA_CLASES=Bin,Furniture,Lamp,Shelter,Bollard,Planter,Bench,Facade` | Todo se rompe en trozos, salvo el mástil, que cae entero |
| Tests | `cargo test --release --workspace` | 183 pasan y 11 fallan: los mismos 11 de antes |

### Fluidez

RTX 4060, `OC_PRUEBA=1`, con el equipo retransmitiendo la pantalla. El antes es la fase 3.

El derrumbe no lo frenaban los gráficos: a 1280x720 el segundo más lento era casi igual (62 fps).
El suelo era un plano infinito, y su caja sin límites estropeaba el índice que usa la física para
saber qué toca a qué. Ahora es una losa maciza de 60 m de grueso (`city_physics::ground`): esa
búsqueda baja de 1,1 a 0,14 ms por paso. No se ha recortado ni un trozo de escombro.

A 1920x1080, la resolución del plan. Diez pasadas seguidas de la versión final, registrando a la vez
la carga del equipo:

| Medida | Mínimo del plan | 8 pasadas sin carga ajena | 2 con carga ajena |
| :--- | :--- | :--- | :--- |
| Plaza intacta | | 192-202 fps | 198 / 124 fps |
| Derribo, segundo más lento | 60 fps | 74,3-79,8 fps | 34,4 / 3,6 fps |
| Fotogramas de más de 33 ms | 0 | 1 en total, de 33,9 ms | 39 / 151 |

En las dos malas, decenas de procesos `omarchy-agent-usage`, ajenos al juego, ocupaban el procesador
en ese momento.

Antes y ahora, en pasadas alternas:

| Segundo más lento del derribo | Antes | Ahora |
| :--- | :--- | :--- |
| 1920x1080 | 65,1 / 56,6 / 54,9 / 24,9 | 74,1 / 79,3 / 75,3 / 2,9 |
| 3840x2160 | 52,8 / 55,7 | 64,7 / 70,3 |

La última pareja a 1920x1080 (24,9 y 2,9) salió con tirones en las dos versiones. Ahí no se registró
la carga, así que la causa es probable, no segura.

Segunda serie, a 1920x1080, con la misma versión. Una pasada cuenta como limpia según el registro de
carga del equipo, con un criterio fijado antes de medir y sin mirar el resultado:

| Medida | Mínimo del plan | 9 pasadas limpias |
| :--- | :--- | :--- |
| Peor fotograma del derribo | 33 ms | 23,4-31,2 ms |
| Derribo, segundo más lento | 60 fps | 71,1-80,1 fps en ocho; 59,2 en una |

Otras diez coincidieron con procesos ajenos (el panel de uso de IA, compilaciones u otro juego); en
seis de ellas hubo fotogramas de más de 33 ms.

Los dos deslices de estas series, revisados en el registro por segundo:

- El segundo a 59,2 fps: el buscador de archivos del sistema (`localsearch-3`) ocupó un núcleo entero
  toda la pasada. El criterio no lo detectaba.
- El fotograma de 33,9 ms: en ese mismo segundo, las otras 15 pasadas no superan 21,1 ms, así que no
  es un punto lento del juego. Coincide con una ráfaga de procesos `gh` y `glab`; la causa es probable,
  no segura.

Serie de confirmación, hasta reunir diez pasadas limpias. Reglas fijadas antes de medir: las mismas y,
además, ningún proceso ajeno por encima de medio núcleo de media.

| Medida | Mínimo del plan | 10 pasadas limpias |
| :--- | :--- | :--- |
| Peor fotograma del derribo | 33 ms | 22,0-30,8 ms |
| Derribo, segundo más lento | 60 fps | 66,7-80,9 fps |

**Los dos mínimos del plan se cumplen en las diez**, con el equipo libre, que es la condición de
referencia del plan. Otras nueve pasadas coincidieron con procesos ajenos y se descartaron; en siete
de ellas hubo fotogramas de más de 33 ms. Con el equipo ocupado, los mínimos no se garantizan.

También se probó a recorrer solo los colisionadores que cambian, en vez de todos. No mejoró los picos
(24,8-32,9 ms en seis pasadas limpias), así que no se incluye.

## Lo que sigue desentonando

- Los coches, salvo el taxi y el autobús, son bloques sencillos. El plan no los incluía.
- Los edificios de fuera de la plaza siguen siendo cajas blancas; se ven al fondo de las avenidas.
