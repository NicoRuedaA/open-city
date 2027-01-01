# Open City Manacor: un municipio entero sin dibujar nada a mano

Fecha: 30/12/2026

Manacor es la primera ciudad que sale entera de los programas que se hicieron para Palma. **El municipio lo escribe una orden, a partir de datos oficiales; a mano solo van cinco ficheros cortos y el programa que modela la iglesia y viste las tres plazas del centro.** Este cuaderno cuenta cómo se hizo, qué falló y qué queda.

Se hizo en dos iteraciones, las dos el mismo día. La primera sacó el municipio entero y la iglesia. La [segunda](#7-segunda-iteración-el-centro-visto-de-cerca) arregló y vistió el centro. Las cifras de los apartados 1 a 4 son las de ahora, con las dos hechas.

Si quieres hacer otro municipio, empieza por [`tools/ciudades/municipio/LEEME.md`](../../tools/ciudades/municipio/LEEME.md). Las órdenes para rehacer Manacor están en [`tools/ciudades/manacor/LEEME.md`](../../tools/ciudades/manacor/LEEME.md).

## Índice
1. [Resultado y fuentes](#1-resultado-y-fuentes)
2. [Qué se aprovechó y qué se rehízo](#2-qué-se-aprovechó-y-qué-se-rehízo)
3. [Cómo se hizo, paso a paso](#3-cómo-se-hizo-paso-a-paso)
4. [La iglesia dels Dolors](#4-la-iglesia-dels-dolors)
5. [Cómo se comprobó](#5-cómo-se-comprobó)
6. [Lo que hubo que añadir al juego](#6-lo-que-hubo-que-añadir-al-juego)
7. [Segunda iteración: el centro, visto de cerca](#7-segunda-iteración-el-centro-visto-de-cerca)
8. [Lo descartado](#8-lo-descartado)
9. [Errores y solución](#9-errores-y-solución)
10. [Pendiente](#10-pendiente)
11. [Para el siguiente municipio](#11-para-el-siguiente-municipio)

## 1. Resultado y fuentes
Los 260 km² del término, a tamaño real y con sus cuestas: Manacor, Porto Cristo, Son Macià, las calas y el campo. Son 4.229 cuadrados de 256 m, 62 MB.

| Qué | Cuánto |
| :--- | :--- |
| Edificios que se levantan | 25.013, y la iglesia aparte. El Catastro da 18.390: una urbanización de casas sueltas cuenta como uno |
| Edificios que toman la altura medida por el IGN | 31 |
| Calles | 12.897 tramos; 181 cruces con semáforo, puestos por regla |
| Tramos de calle elevados | 16, en 10 tableros. Ningún túnel |
| Árboles | 1.187.376, donde los ve el láser del IGN (fuera de calles estrechas) |
| Mobiliario y vehículos aparcados | 25.679 piezas (193 en la tesela central), 1.359 de ellas faroles de pared |
| Paseos peatonales | 986 tramos (20 en la tesela central) |

Las fuentes son las de Palma: Catastro e IGN, bajados el 30-12-2026. No hay nada de OpenStreetMap. La iglesia, las plazas, las calles del centro y las torres se midieron con Catastro, el láser del IGN ([`reconstructor`](../../reconstructor/LEEME.md)) y la ortofoto PNOA, y se compararon con fotos de Wikimedia Commons que no están en el proyecto.

## 2. Qué se aprovechó y qué se rehízo
- **Los programas de Palma se sacaron a `tools/ciudades/municipio/`** y ahora son de todas las ciudades. Lo que era de Palma pasó a `palma/datos.toml`. Palma, rehecha con ellos en la primera iteración, dio los mismos ficheros byte a byte. Con los de la segunda ya no saldría igual: ver [Pendiente](#10-pendiente).
- **El centro no se dibujó a mano**, como sí se hizo con la Plaça d'Espanya. Hay un solo distrito, sin calles, encima del municipio: sirve para poner la iglesia, las tiendas y los encargos.
- **La iglesia dels Dolors** es un modelo nuevo (`dolors.py`). El escritor de modelos es el de Santander, que pasó a `tools/ciudades/glb.py`.

## 3. Cómo se hizo, paso a paso
### Los números de la ciudad
Van en [`datos.toml`](../../tools/ciudades/manacor/datos.toml).

1. **El código del Catastro**, 07033. No es el del INE ni el postal.
2. **El recuadro que se baja**, con algo de margen alrededor del término.
3. **El centro.** El de la iglesia cae en el punto (128, 128) del juego. El mapa no se gira: su norte es el de verdad.
4. **El casco antiguo.** Se calculó con los años de las casas: la zona donde al menos la mitad son de 1930 o antes. Con 1900 salían cuatro trozos sueltos.

### De los datos al juego
Una orden, `rehaz.py manacor`, da estos pasos. Los tiempos son con los datos ya bajados y 8 trabajos a la vez, en un Ryzen 5 7600X.

| Paso | Qué hace | Tiempo |
| :--- | :--- | :--- |
| `descarga.py` | Baja edificios, parcelas, calles, alturas y suelo: 1,9 GB. Lo más lento es el suelo, con 840 peticiones y 417 MB | Depende del servidor |
| `lee.py` | Junta todo en un fichero de trabajo | 46 s |
| `mosaico.py` | Pasa las alturas y la vegetación a una rejilla de 2 m | 52 s |
| `genera.py` | Hace las calles, las cuestas, las casas y los árboles, y escribe las teselas | 9 min |
| `dolors.py` | Modela la iglesia | Menos de 1 s |

Cómo decide cada programa el ancho de una calle o el estilo de una casa está en [`municipio/LEEME.md`](../../tools/ciudades/municipio/LEEME.md).

Antes de abrir el juego se miró el resultado desde arriba con `mira.py`. Ahí ya se ven las calles cortadas y los edificios que faltan.

### Lo que se escribió a mano
| Fichero | Qué lleva |
| :--- | :--- |
| [`city.toml`](../../ciudades/manacor/city.toml) | Dónde se empieza, el coche, el quiosco de prensa de la plaza de Weyler, las tiendas y los encargos |
| [`streets/d0_0.toml`](../../ciudades/manacor/streets/d0_0.toml) | Un distrito vacío, para poder colocar lo anterior |
| [`crowd/d0_0.toml`](../../ciudades/manacor/crowd/d0_0.toml) | Tres recorridos a pie con paradas por las plazas del Rector Rubí, de Weyler y de sa Bassa |
| [`territorio/municipio.toml`](../../ciudades/manacor/territorio/municipio.toml) | Cuántos coches y gente hay, el nivel del mar, los edificios singulares y los marcadores del mapa |
| [`datos.toml`](../../tools/ciudades/manacor/datos.toml) | Los números de arriba |

### Los edificios singulares
La iglesia del Convent, su claustro, la parroquia de Porto Cristo y las tres torres históricas (Torre del Palau, Torre de ses Puntes y Torre dels Enagistes) se buscaron por referencia catastral, planta y altura medida con el láser del IGN. En `municipio.toml` se les da un estilo y una altura por piso; la forma sigue siendo la del Catastro.

## 4. La iglesia dels Dolors
Es el único modelo propio. Se hizo con la skill [edificio-real](../../skills/edificio-real/SKILL.md), en este orden:

1. **La planta**, del Catastro: 2.461 m².
2. **Las alturas**, con [`reconstructor`](../../reconstructor/LEEME.md), que baja las que midió el láser del IGN cada 2,5 m.
3. **El eje.** Se giraron las medidas para alinearlas con la nave, que va a 42,1° del este. Solo entonces se leen por separado la nave, el crucero, el cimborrio y las capillas.
4. **Los detalles**, mirando fotos: ventanas, contrafuertes, rosetón con vidriera, fachada sin acabar, arquería ciega gótica con columnillas, banda almohadillada bajo el rosetón, puertas de madera con tachuelas y gárgolas. Su tamaño va a ojo.
5. **El modelo y las plazas**, escritos por [`dolors.py`](../../tools/ciudades/manacor/dolors.py): 19.100 triángulos (con texturas propias CC0 de piedra marés, teja y madera en `models/tex/`), 70 cajas de colisión, escalinata de marés que absorbe la pendiente real del solar y 43 piezas de mobiliario en las plazas del Rector Rubí, de Weyler y de sa Bassa.
6. **La comparación** con el láser, y vuelta a corregir. Así se vio que las capillas del norte medían 14,4 m en vez de 11 y que un muro se salía 1,4 m de la planta.

| Parte | Láser | Modelo |
| :--- | :--- | :--- |
| Nave | 26 m | 27,0 m |
| Cimborrio | 37 m | 36,8 m |
| Brazo norte / brazo sur | 26 / 27 m | 26,9 / 26,8 m |
| Cabecera | 27 m | 26,7 m |
| Capillas norte / capillas sur | 11 / 13 m | 11,2 / 11,2 m |
| Vicaría | 12 m | 11,6 m |
| Cuerpo bajo del oeste | 8 m | 7,2 m |
| Campanario | No sale | 75 m, sin medir |

Son medianas, y el láser viene redondeado al metro. En toda la iglesia, sin contar la torre, la diferencia mediana es de 0,1 m y el 71 % de los puntos queda a menos de 3 m.

## 5. Cómo se comprobó
Esto es de la primera iteración. Lo de la segunda está en [su apartado](#cómo-se-comprobó-la-segunda).

- **Se rehace igual.** La orden, lanzada entera otra vez, dio los mismos ficheros byte a byte.
- **Las demás ciudades siguen bien.** Pasaron las 811 pruebas del proyecto y `cargo comprobar` dio por buenas las seis.
- **Se recorrió solo**, con `OC_PRUEBA=municipio`: 240 m a 20 m/s por las calles del centro, de Porto Cristo y del campo, siempre con el suelo puesto.
- **Fluidez.** Con calidad alta, a 1920 × 1080 y en una RTX 4060, el segundo más lento fue de 58–59 fps en el centro, 69 en Porto Cristo y 105–123 en el campo. Se midió sin ventana.

## 6. Lo que hubo que añadir al juego
- Una ciudad con municipio funciona sin ningún distrito dibujado a mano (suelo, lo que se cae, gente en cuesta y desgaste).
- `OC_PRUEBA=municipio` acepta puntos sueltos, para probar ciudades que no son Palma.

## 7. Segunda iteración: el centro, visto de cerca
La primera dejó el municipio completo, pero el centro se veía mal a pie de calle: cajas de colores saliendo de las casas, escaparates en blanco y plazas vacías. **Primero se arregló el motor y después se vistió el mapa.** Decorar encima de esos fallos solo los habría tapado.

### Lo que se arregló primero
Ninguno de estos cinco fallos es del mapa de Manacor: estaban en el juego o en los programas comunes, así que otro municipio también los habría tenido. Cada uno, con su causa, está en [Errores y solución](#de-la-segunda-iteración).

1. Las cajas que sobresalían de las casas.
2. Los escaparates sin interior.
3. Los bancos, la gente y el quiosco, hundidos 15 cm en las plazas.
4. Las casas a saltos en las cuestas y las farolas dentro de los cruces.
5. Las motos con las ruedas huecas y la señal de paso de peatones sin dibujo.

### Lo que se añadió después
| Parte | Qué cambió |
| :--- | :--- |
| Iglesia dels Dolors | Texturas de piedra marés, teja y madera en vez de colores lisos. Escalinata y zócalo que salvan los 0,55 m de cuesta de la fachada. Puertas, arquería, vidriera y gárgolas |
| Plazas del Rector Rubí, de Weyler y de sa Bassa | 43 piezas (23, 10 y 10), colocadas por `dolors.py`; 15 personas que pasean y se paran; un quiosco donde se lee la prensa, en Weyler |
| Calles | Remiendos de asfalto, tapas de alcantarilla, manchas, hojas y alcorques. Charcos al llover, solo donde la calzada es casi llana |
| Suelo de losas | Mate en seco; se oscurece y brilla al mojarse |
| Palmeras | Tronco con escamas y hojas con foliolos, en vez de láminas lisas |
| Torres del Palau, de ses Puntes y dels Enagistes | 13, 9 y 10 m, medidos con el láser del IGN, y su marca en el mapa |

La forma de la iglesia no se tocó: comparada otra vez con el láser, da lo mismo que en la tabla del [apartado 4](#4-la-iglesia-dels-dolors).

### Antes y después
Contado leyendo las teselas de las dos iteraciones:

| Qué | Primera | Segunda |
| :--- | ---: | ---: |
| Triángulos de la iglesia | 16.705 | 19.100 |
| Paseos de peatones, en todo el municipio | 514 | 983 |
| Paseos en la tesela del centro | 1 | 20 |
| Piezas en la calle, en todo el municipio | 16.857 | 24.329 |
| – Papeleras | 175 | 2.920 |
| – Bancos | 112 | 791 |
| – Bolardos | 0 | 4.957 |
| – Farolas | 5.045 | 4.299 |
| – Señales de paso de peatones | 732 | 612 |
| Árboles en la tesela del centro | 90 | 35 |

Hay menos farolas, señales y árboles a propósito: se quitaron los que caían en un cruce, pegados a una fachada o en mitad de una calle estrecha.

### El Carrer d'en Bosch no era demasiado estrecho
Parecía taponado. Antes de ensancharlo se midió, con el Catastro y la ortofoto del IGN: 4,75 m de fachada a fachada, y 8,34 m el Carrer de l'Amargura. La anchura estaba bien. Lo que tapaba la calle eran las cajas, un árbol plantado en medio y los escaparates en blanco. Con eso arreglado quedó libre, sin tocar los toldos. **Si algo no cabe, mide antes de cambiar el mapa.**

### Cómo se comprobó la segunda
- **Pruebas**: pasan 813, dos más que antes, y ninguna falla; `cargo comprobar` da por buenas las seis ciudades.
- **Capturas** en siete vistas del centro (`tools/comparar/vistas.json`), en seco y con lluvia (`OC_LLUVIA=0.9`).
- **Fluidez**: 125,2 fps de media en una RTX 4060, a 1080 × 947 y calidad alta. El 5 % más lento de los fotogramas pasa de 13,49 ms, unos 74 fps. No se puede comparar con la primera, que midió el peor segundo y a más resolución.

**Medido**: las torres, la cuesta de la fachada, el ancho de las dos calles y que las piezas de las plazas no pisan calzada ni fachadas. **Visto en fotos, sin copiarlas**: la composición de la fachada, los locales, el quiosco, los bolardos y los muebles de las plazas. **A ojo**: el tamaño de molduras, tachuelas y gárgolas, y el sitio exacto de mesas y sombrillas.

### Puesta al día del 31-12-2026
Se volvió a dibujar con los programas de Algaida y Montuïri. Casas, árboles y paseos son los mismos. Cambia esto:

- **1.359 faroles de pared** en las calles estrechas. El Carrer d'en Bosch estaba a oscuras de noche.
- **Sin pasos de cebra cruzados.**
- **Las calles, a su altura de verdad.** Las casas tiraban de ellas. La diferencia media con el relieve del IGN baja de 12 cm a 1, y la mayor, de 6,4 m a 1,9. La plaza de la iglesia estaba unos 70 cm hundida. A cambio, el suelo de dentro de alguna casa en cuesta queda hasta 3 m por encima del real: no se ve.

Fluidez en una RTX 4060, de día, el segundo más lento a 20 m/s: 61 imágenes por segundo junto a la iglesia, 63 en el Carrer d'en Bosch y 86 en Porto Cristo.

No hizo falta rehacerlo todo: bastó `genera.py` y después `dolors.py`, sin bajar nada ni recalcular alturas.

### Estilo de pueblo, 1-1-2027
Se puso `village = true` en `datos.toml` y se volvió a dibujar, sin bajar nada. Edificios, cruces, coches y faroles son los mismos. Cambia esto:

- **21.537 de los 25.013 edificios llevan fachada de pueblo**: portal, ventanas con persiana y tejado de teja. A 300 m de la iglesia son 851 de 1.332. Los de cuatro plantas o más siguen igual.
- **Las calles estrechas son de asfalto**, con un hilo de acera. Eran de losas: 27 hectáreas en todo el término.
- **Hay menos escaparates.** A 300 m de la iglesia los enseñan 341 edificios; antes, 828. Los 69 de comercio u oficina que lo tenían lo conservan.
- **Se puede entrar en 2.295 edificios más**, 24.172 en total: almacenes pequeños que eran naves y ahora son casas de piedra.
- **El piso de 131 casas en cuesta cambia más de 0,5 m**, por los arreglos hechos ese día en Palma (apartado 8 de [su cuaderno](palma.md)). Las casas con más de 5 cm de suelo de la calle dentro bajan de 1.233 a 138, y los bultos de acera de más de 0,3 m, de 400 a 150 m.
- **La gente ya casi no atraviesa tapias**: 138 sitios, y antes 1.471. Había también 4 km de tapia dentro de la calzada, y ya no queda ninguno (mismo apartado del cuaderno de Palma).

La fluidez es parecida a la del mapa anterior. El segundo más lento a 20 m/s, sin esperar a la pantalla (`OC_NO_VSYNC=1`): 105 imágenes por segundo en la plaça del Rector Rubí (antes, 105), 112 en el Carrer Nou (117), 97 en el Carrer d'en Bosch (103) y 133 en Porto Cristo (135).

`OC_PRUEBA=cuestas` no sirve aquí: contesta «esta ciudad no tiene cuestas» con los dos mapas, porque busca el suelo de un distrito hecho a mano y Manacor no tiene ninguno.

## 8. Lo descartado
- **Dibujar a mano la plaza del Rector Rubí.** El municipio ya da las casas, las calles y las cuestas de verdad, y un distrito a mano obliga a unir los bordes. Solo compensa si se quiere más detalle que el de los datos.
- **Girar el municipio.** Palma va girada porque su plaza ya lo estaba. Aquí no hace falta.
- **Usar las fotos en el modelo.** Son CC BY-SA, que obliga a publicar igual lo que se haga con ellas.

## 9. Errores y solución
### De la primera iteración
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

### De la segunda iteración
| Qué pasó | Por qué | Solución |
| :--- | :--- | :--- |
| Cajas rosas, naranjas o blancas sobresaliendo de casas en el centro (Amargura, Bosch, Weyler) | `dress_district` suponía que el distrito `(0, 0)` siempre era una cuadrícula dibujada a mano y sustituía mallas de casas del territorio por cajas AABB | Restringir `dress_district` a distritos `grid` y no tocar primitivas glTF con nombre |
| Todos los escaparates del centro salían blancos o grises sin interior | `glass.wesl` medía la altura del escaparate contra la cota absoluta del mundo (~87 m) en lugar de la altura local sobre el suelo | Calcular la altura local desde la geometría del vidrio (`pane.size.y` y `pane.at.y`) |
| Carrer d'en Bosch parecía taponado pese a medir 4,75 m reales de fachada a fachada | Además de los bloques de `dress_district`, `tesela.py` plantaba árboles sobre calles `LOSAS` estrechas y no comprobaba colisión con casas tras apartarlos de la calzada | Volver a comprobar `casas` tras mover el árbol y no plantar árboles en `LOSAS` a menos de 3,4 m de una fachada |
| La tesela central solo tenía 1 paseo peatonal (a más de 120 m del inicio) | `superficies.py::paseos()` solo partía las manzanas por calles con tráfico (`calzada`), dejando los cascos antiguos peatonales como bloques cerrados | Cortar también por calles estrechas (`estrechas` menos un margen de fachadas), pasando de 1 a 20 paseos en `(0, 0)` |
| Mobiliario, peatones de `crowd/` y el quiosco se hundían 15 cm en las plazas del municipio | En `territorio/`, el suelo de aceras y plazas sube `KERB_M` (+0,15 m) sobre la altura base de calzada que devuelve `City::soil()` | Sumar `KERB_M` en `plaza.rs`, `rocketbox.rs` y `stickup.rs` cuando el punto cae en territorio |
| Saltos bruscos de altura en casas en pendiente y farolas dentro de cruces | `cotas()` compartía una misma cota base por módulos de 16 m y `tesela.py` solo filtraba el mobiliario contra la calzada local del tramo | Calcular la base de cada casa sobre su propia planta y limpiar el mobiliario contra la calzada y las fachadas globales en `genera.py` |
| Las calles empedradas brillaban como mojadas a pleno sol | `Skin::Flags` heredaba la rugosidad pulida (`losas_arm`) hecha para la pizarra del monumento de Palma | Dejar `Skin::Flags` mate en seco (`roughness 0,88`) conservando oclusión normal y brillo húmedo al llover |
| Las motos tenían las ruedas huecas y la señal de paso de peatones no llevaba dibujo | A los dos modelos del municipio les faltaban esas partes | Ruedas cerradas, con llantas, guardabarros y faros, y el dibujo de la señal S-13 (`territory/props.rs`) |

## 10. Pendiente
- Los edificios singulares sin modelo propio (iglesia del Convent, claustro, parroquia de Porto Cristo y las tres torres —Palau, ses Puntes y Enagistes—) tienen la planta y la altura medidas por Catastro y láser del IGN, pero usan los estilos arquitectónicos genéricos del motor (`gothic`, `castle` y `palace`), sin fachada a medida.
- **Medir el campanario.** Los 75 m salen de sus proporciones en una foto lejana y coinciden con las guías de viaje.
- Quitar dos triángulos de suelo de patio que asoman unos 0,4 m por delante de la escalinata, uno a cada lado.
- Comprobar andando que se choca bien con la iglesia, la escalinata y el quiosco.
- La iglesia no se puede visitar por dentro.
- Los encargos y las tiendas tienen que estar en el distrito del centro, así que no hay ninguno en Porto Cristo.
- Sin dibujo propio: el hipódromo, las Coves del Drach y el puerto de Porto Cristo.
- Revisar visualmente dentro del juego las torres de ses Puntes y dels Enagistes y la fachada marítima de Porto Cristo tras la regeneración.
- **Decidir si vuelven tiendas al centro.** Con el estilo de pueblo, a 300 m de la iglesia pueden llevarla 461 edificios; antes, 1.170. `shopping`, en `datos.toml`, marca calles comerciales. Hay una lista oficial que serviría: las calles donde el Ayuntamiento no deja convertir en vivienda los locales de planta baja (Pleno de 8-4-2024, [BOIB núm. 50, de 16-4-2024](https://intranet.caib.es/eboibfront/pdf/es/2024/50/1159689)). Con ellas serían 534. Sin aplicar.
- Jugarlo a mano. Hasta ahora lo han recorrido pruebas automáticas y vistas de cámara.

## 11. Para el siguiente municipio
1. Sigue [`municipio/LEEME.md`](../../tools/ciudades/municipio/LEEME.md), apartado 2, con los ficheros de Manacor delante.
2. Mira el resultado con `mira.py` y después en el juego, también a pie de calle: los fallos de la segunda iteración no se veían desde arriba.
3. Busca los edificios singulares por su dirección, no por estar cerca o ser grandes.
4. Haz modelo propio solo de lo que se reconoce de lejos. Es lo que más trabajo lleva.
5. Apunta en su cuaderno lo que falle.

**Si haces varios a la vez**, medido con Manacor en un ordenador de 30 GB de memoria y 6 núcleos:

- Cada copia del proyecto ocupa 7 GB, más unos 3 si prepara su propio juego. Los datos, unos 5 GB más.
- `mosaico.py` llegó a 3,6 GB de memoria y `genera.py`, con 2 trabajos a la vez, a 2,4. No se midieron hasta el final, así que el máximo puede ser algo mayor.
- Reparte `--hilos` entre todos y no prepares dos juegos al mismo tiempo.
