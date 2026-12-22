# Plaza realista, fase 0: monumento, suelo y una fachada

Prueba de la fase 0 de [PLAN_PLAZA_REALISTA.md](PLAN_PLAZA_REALISTA.md): una zona pequeña
acabada al máximo para decidir si se extiende al resto de la plaza.

## Fotos consultadas

Todas de Wikimedia Commons. Solo se han mirado; ninguna se copia ni se distribuye.

| Foto | Autor | Licencia | Para qué |
| :--- | :--- | :--- | :--- |
| Mercat, Palma, Illes Balears, Spain - panoramio (17).jpg | Foto Fitti | CC BY-SA 3.0 | Fachada y toldos |
| Mercat, Palma, Illes Balears, Spain - panoramio.jpg | Foto Fitti | CC BY-SA 3.0 | Monumento de frente y pavimento |
| Vista plaça d'Espanya IV.jpg | Chixoy | CC BY-SA 4.0 | Monumento por detrás, setos y pavimento |

## Diferencias encontradas y qué se ha hecho

| Zona | Antes | En las fotos | Ahora |
| :--- | :--- | :--- | :--- |
| Pedestal | Cajas giradas de un solo color | Piedra tosca rosada a hiladas, más ancha abajo | 51 piedras con relieve, cada una rompible |
| Inscripción | Texto inventado | «MALLORCA / AL / CONQ·IS…» delante y «31 / DICIEMBRE / 1229» detrás | Letras de metal. El final de «CONQUISTADOR» lo tapa la estatua en la foto: es una deducción |
| Agua | Plancha mate | No se ve en estas fotos | Ondas y reflejo del cielo |
| Bordillo y barandilla | De una pieza, no se rompían por partes | Barandilla metálica baja | Por tramos rompibles |
| Pavimento | Gris liso casi negro | Losas grandes de pizarra, algo brillantes | Losas con junta, relieve y brillo |
| Cielo y luz | Azul plano y nubes de cartón | Cielo con nubes; sombras claras y azuladas | Cielo real de Poly Haven, que además ilumina y se refleja |
| Fachada | Ventanas sencillas tapadas por un escaparate falso | Sillería crema, miradores, balcones de forja, persianas verdes, toldos oscuros | Hecha en la parcela `d1_0_m09_14`, con su tienda; se han quitado los dos escaparates falsos que la tapaban |

Quedan fuera de esta fase y siguen distintos: setos, palmeras, árboles de hoja caída, mobiliario
y los demás edificios.

## Dos fallos que explicaban el mal aspecto

- Las piezas no llevaban los datos que necesita el relieve de las texturas y el motor lo ignoraba.
- La cara de arriba del suelo estaba al revés, y por eso las sombras de contacto lo oscurecían.

## Comprobado en el juego (2026-12-22)

| Prueba | Cómo se repite | Resultado |
| :--- | :--- | :--- |
| Romper el pedestal | `OC_PRUEBA=monumento` | 10 misiles a la base: caen las 51 piedras y las dos estatuas |
| Derribar la fachada | `OC_PRUEBA=derrumbe OC_PRUEBA_FACHADA=1` | Cae planta a planta; 395 de 726 piezas |
| Andar por la zona | `OC_PRUEBA=paseo` | Llega a 15 de 17 puntos. El 15 lo corta algo fuera de la zona cambiada, sin identificar; el 16 es el agua y debe estar cortado |
| Tests | `cargo test --release --workspace` | 171 pasan y 11 fallan: los mismos 11 de antes |
| `city_tools validate` | parcela `d1_0_m09_14` | Mismo error que antes: 726 nodos, límite 512 |

## Fluidez antes y después

RTX 4060, 1920x1080, `OC_PRUEBA=1`, pasadas alternadas el 2026-12-22. Solo cuentan las hechas con
el equipo tranquilo: tres de antes y cuatro de después. Se descartan otras tres en las que el
equipo iba más lento por causas ajenas.

| Medida | Antes (`226a9e9`) | Después | Mínimo del plan |
| :--- | :--- | :--- | :--- |
| Plaza intacta, media | 231 fps | 217 fps | - |
| Derribo, media | 76 fps | 79 fps | - |
| Derribo, segundo más lento | 62, 54 y 32 fps | 62, 66, 55 y 62 fps | 60 fps |
| Derribo, peor fotograma | 35, 35 y 61 ms | 34, 28, 39 y 34 ms | 33 ms |

Lo nuevo cuesta un 6 % con la plaza intacta y no empeora el derribo. El mínimo del plan no se
cumple en todas las pasadas, y antes de los cambios tampoco: tres de las cuatro nuevas llegan a
60 fps en el segundo más lento y solo una se queda por debajo de 33 ms en todos los fotogramas.

Al repetirlo, la versión de antes necesita el `manifest.toml` original de `d1_0_m09_14`: no conoce
el campo `facade`, descarta el edificio entero y sale más rápida de lo que es.

## Decisión

Nico dio el visto bueno a esta zona el 2026-12-22. Lo siguiente es la fase 1 del plan.
