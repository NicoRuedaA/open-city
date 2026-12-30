# Open City Manacor: un municipio entero sin dibujar nada a mano

Fecha: 30/12/2026

Manacor es la primera ciudad que sale entera de los programas que se hicieron para Palma. Este cuaderno cuenta qué hubo que cambiar para que sirvieran en otro sitio, y cómo se midió y se modeló su iglesia.

Si quieres hacer otro municipio, empieza por [`tools/ciudades/municipio/LEEME.md`](../../tools/ciudades/municipio/LEEME.md). Las órdenes para rehacer Manacor están en [`tools/ciudades/manacor/LEEME.md`](../../tools/ciudades/manacor/LEEME.md).

## Índice
1. [Resultado y fuentes](#1-resultado-y-fuentes)
2. [Qué se aprovechó y qué se rehízo](#2-qué-se-aprovechó-y-qué-se-rehízo)
3. [Cómo se hizo, paso a paso](#3-cómo-se-hizo-paso-a-paso)
4. [Lo que hubo que añadir al juego](#4-lo-que-hubo-que-añadir-al-juego)
5. [Lo descartado](#5-lo-descartado)
6. [Errores y solución](#6-errores-y-solución)
7. [Pendiente](#7-pendiente)

## 1. Resultado y fuentes
Los 260 km² del término, a tamaño real y con sus cuestas: Manacor, Porto Cristo, Son Macià, las calas y el campo. Son 4.229 cuadrados de 256 m, 62 MB.

| Qué | Cuánto |
| :--- | :--- |
| Edificios que se levantan | 25.013, y la iglesia aparte. El Catastro da 18.390: una urbanización de casas sueltas cuenta como uno |
| Edificios que toman la altura medida por el IGN | 37 |
| Calles | 12.897 tramos; 181 cruces con semáforo, puestos por regla |
| Tramos de calle elevados | 16, en 10 tableros. Ningún túnel |
| Árboles | 1.190.000, donde los ve el láser del IGN |

Las fuentes son las de Palma: Catastro e IGN, bajados el 30-12-2026. No hay nada de OpenStreetMap. La iglesia se midió con [`reconstructor`](../../reconstructor/LEEME.md) y se miró en fotos de Wikimedia Commons que no están en el proyecto.

## 2. Qué se aprovechó y qué se rehízo
- **Los programas de Palma se sacaron a `tools/ciudades/municipio/`** y ahora son de todas las ciudades. Lo que era de Palma pasó a `palma/datos.toml`. Palma, rehecha con ellos, dio los mismos ficheros byte a byte.
- **El centro no se dibujó a mano**, como sí se hizo con la Plaça d'Espanya. Hay un solo distrito, sin calles, encima del municipio: sirve para poner la iglesia, las tiendas y los encargos.
- **La iglesia dels Dolors** es un modelo nuevo (`dolors.py`). El escritor de modelos es el de Santander, que pasó a `tools/ciudades/glb.py`.

## 3. Cómo se hizo, paso a paso
1. Se buscó el código del Catastro: 07033. No es el del INE ni el postal.
2. Se bajaron los datos. La capa que más tarda es la del suelo: 840 peticiones y 417 MB.
3. Se calculó el casco antiguo con los años de las casas: donde la mitad son de 1930 o antes. Con 1900 salían cuatro trozos sueltos.
4. Se generó el municipio y se miró desde arriba con `mira.py`, sin abrir el juego.
5. Se midió la iglesia con el modelo de edificios del IGN, girando las medidas al eje de la nave. En esa rejilla se leen solos la nave, el crucero, el cimborrio y las capillas.
6. Se buscaron los demás edificios singulares por dirección, planta y altura: la iglesia y el claustro del Convent, y la parroquia de Porto Cristo.

## 4. Lo que hubo que añadir al juego
- Una ciudad con municipio funciona sin ningún distrito dibujado a mano (suelo, lo que se cae, gente en cuesta y desgaste).
- `OC_PRUEBA=municipio` acepta puntos sueltos, para probar ciudades que no son Palma.

## 5. Lo descartado
- **Dibujar a mano la plaza del Rector Rubí.** El municipio ya da las casas, las calles y las cuestas de verdad, y un distrito a mano obliga a unir los bordes. Solo compensa si se quiere más detalle que el de los datos.
- **Girar el municipio.** Palma va girada porque su plaza ya lo estaba. Aquí no hace falta.
- **Usar las fotos en el modelo.** Son CC BY-SA, que obliga a publicar igual lo que se haga con ellas.

## 6. Errores y solución
| Qué pasó | Por qué | Solución |
| :--- | :--- | :--- |
| Se tomó por el Convent un edificio que no era | Se eligió por estar cerca y ser grande; daba a la calle Major | Se cruzaron las direcciones del Catastro con las alturas: la iglesia es la única con una nave de 23 m en la plaza del Convent |
| La iglesia tenía tapia y hierba alrededor | Al no levantarla, su solar quedaba vacío | Los edificios con modelo propio cuentan como los demás (suelo llano, sin árboles), y solo no se levantan |
| Un árbol de 25 m dentro del campanario | El Catastro no da la torre entre los cuerpos del edificio, solo en su contorno, y el láser la toma por una copa | Con modelo propio se usa el contorno entero, y no hay árboles a menos de 5 m |
| `mira.py` no abría ninguna tesela | Le faltaba leer los muelles, añadidos después al formato | Arreglado: al cambiar lo que escribe `tesela.py`, hay que cambiar también `mira.py` |
| Cinco pruebas fallaban al añadir la ciudad | Recorren todas las ciudades y daban por hecho que tienen calles dibujadas a mano | Se saltan los distritos sin calles |
| Muchas fincas de la ciudad se tomaban por campo | Se miraba si la referencia empezaba por «07», y las parcelas urbanas también pueden empezar así | Una finca del campo lleva el código del municipio y una letra (`marco.rustica`). En Palma afecta a 763 parcelas de 45.348 |
| La torre no sale en el láser | Es demasiado fina para una rejilla de 2,5 m | Su altura sale de las proporciones con el cimborrio en una foto lejana |
| El juego se cerró al irse de golpe a otro pueblo, una vez de varias | Dos tareas del final de cada fotograma no tenían orden: una tocaba un coche aparcado que la otra acababa de quitar con su tesela | Van en orden, y hay una prueba que lo fuerza. Le pasaba también a Palma |
| La primera captura salía bajo tierra | `OC_CAM` va en alturas de verdad, y Manacor está a 87 m sobre el mar | Mirar antes la altura del suelo |

## 7. Pendiente
- Los tres edificios singulares del municipio (la iglesia del Convent, su claustro y la parroquia de Porto Cristo) tienen la planta y la altura de verdad, pero la fachada es la genérica del estilo gótico del juego, con contrafuertes y almenas. No se ha comparado con fotos.
- **Medir el campanario.** Los 75 m no están medidos.
- La iglesia no se puede visitar por dentro.
- Los encargos y las tiendas tienen que estar en el distrito del centro, así que no hay ninguno en Porto Cristo.
- Sin dibujo propio: las torres dels Enagistes y de ses Puntes, el hipódromo, las Coves del Drach y el puerto.
- **Fluidez.** Con calidad alta, a 1920 × 1080 y en una RTX 4060, el segundo más lento a 20 m/s fue de 58–59 fps en el centro, 69 en Porto Cristo y 105–123 en el campo. Se midió sin ventana.
- Jugarlo a mano. Hasta ahora lo han recorrido pruebas automáticas.
