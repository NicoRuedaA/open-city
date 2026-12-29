# Palma: de dónde sale su término municipal y cómo se rehace

`ciudades/palma/territorio` es el término municipal de Palma en la isla de Mallorca, a tamaño real y con sus cuestas. Rodea a la Plaça d'Espanya, que sigue dibujada a mano en `ciudades/palma`.

## Índice
1. [Fuentes](#1-fuentes)
2. [Rehacerlo](#2-rehacerlo)
3. [Cómo se colocan los datos](#3-cómo-se-colocan-los-datos)
4. [Relieve](#4-relieve)
5. [Calles](#5-calles)
6. [Edificios](#6-edificios)
7. [Suelo, árboles y mobiliario](#7-suelo-árboles-y-mobiliario)
8. [Ficheros que se escriben](#8-ficheros-que-se-escriben)
9. [Lo que no está en los datos](#9-lo-que-no-está-en-los-datos)

## 1. Fuentes
Consultadas el 28 y el 29-12-2026. No se usa OpenStreetMap ni ninguna foto.

| Qué | De dónde | Condiciones |
| :--- | :--- | :--- |
| Edificios (huella, plantas, uso y año), parcelas y direcciones | Catastro INSPIRE, municipio 07040: `A.ES.SDGC.BU`, `.CP` y `.AD` | Reutilizable citando a la Dirección General del Catastro |
| Ejes de las calles y carreteras, vías de tren, aeropuerto, puerto, costa y agua | IGN, `api-features.idee.es` | CC BY 4.0 scne.es |
| Ocupación del suelo (SIOSE de Alta Resolución) | IGN, la misma API, `landcoverunit` | CC BY 4.0 scne.es |
| Altura del suelo, un punto cada 2 m | IGN, WCS `wcs-inspire/mdt`, `Elevacion4258_2` | CC BY 4.0 scne.es |
| Altura de la vegetación y de los edificios, cada 2,5 m | IGN, WCS `mds`, `mdsn_v025` y `mdsn_e025` | CC BY 4.0 scne.es |
| Límite del término | IGN, `api-features.ign.es` | CC BY 4.0 scne.es |

Texto que hay que citar: «Datos de edificios: Dirección General del Catastro» y «Obra derivada de MDT02, MDSnV2,5, SIOSE AR e IGR-RT, CC-BY 4.0 scne.es».

## 2. Rehacerlo
```bash
uv venv $V && uv pip install --python $V/bin/python numpy scipy shapely pyproj tifffile imagecodecs mapbox_earcut lxml pillow zstandard
$V/bin/python -I tools/ciudades/palma/descarga.py $DATOS
$V/bin/python -I tools/ciudades/palma/lee.py $DATOS $TRABAJO/datos.pickle
$V/bin/python -I tools/ciudades/palma/mosaico.py $DATOS $TRABAJO
$V/bin/python -I tools/ciudades/palma/genera.py $DATOS $TRABAJO ciudades/palma
cargo run -p city_tools -- validate palma
```

- Los datos ocupan 2,7 GB. `descarga.py` no vuelve a bajar lo que ya está.
- `genera.py` tarda unos 10 minutos en un M1 Pro y unos 13 en un PC de 12 hilos con `--hilos 6`, y llega a ocupar 15 GB de memoria. Con los mismos datos sale siempre lo mismo.
- `--hilos 4` usa menos memoria a cambio de tardar más. `--repite` aprovecha la preparación y el relieve de la vez anterior.
- `--solo x0,z0,x1,z1` rehace unas pocas teselas. **Borra las demás del destino**: úsalo con una copia de la ciudad. `mira.py` las dibuja desde arriba sin abrir el juego.

| Archivo | Qué hace |
| :--- | :--- |
| `descarga.py` | Baja los datos |
| `marco.py` | Pasa de las coordenadas oficiales a las del juego |
| `lee.py` | Lee los GML y las capas y los deja en un fichero de trabajo |
| `alturas.py`, `mosaico.py` | Juntan las alturas y la vegetación en rejillas de 2 m |
| `calles.py` | Anchos, carriles, sentidos y cruces |
| `casas.py` | Volúmenes, estilo de fachada y reparto en parcelas |
| `puentes.py` | Qué calle pasa por encima de cuál, los tableros y los túneles |
| `relieve.py` | El suelo con cuestas por el que se anda y se conduce |
| `superficies.py` | De qué es el suelo en cada sitio, y las marcas viales |
| `tesela.py` | Contenido de cada tesela y cómo se escribe |
| `genera.py` | Todo lo anterior, en orden |
| `mira.py` | Dibuja un trozo para revisarlo |

**No se edita a mano** nada de `territorio/`, salvo `municipio.toml`.

## 3. Cómo se colocan los datos
- Los datos están en ETRS89 / UTM 31N (EPSG:25831), que en España es el sistema oficial (Real Decreto 1071/2007).
- La plaza que ya existía mira a 41,5° del norte. El municipio entero va girado lo mismo, así que **el norte del juego es el noreste real**. Girar no estira nada.
- La plaza está dibujada algo más pequeña que la real. La diferencia, de hasta 22 m, se reparte en los primeros 220 m alrededor. Más allá, todo está a su tamaño.
- El juego va por teselas de 256 × 256 m: 3.560 en total, 320 de ellas de Cabrera.
- **Cabrera está más cerca.** Entre Palma y el archipiélago hay unos 45 km de mar. En el juego se quitan (`CABRERA`, en `marco.py`): la isla queda al sur de la bahía, con su tamaño, su forma y su orientación. Se llega en barco, desde el Moll Vell.

## 4. Relieve
- La cota 0 es la del IGN: el nivel medio del mar en Alicante. El agua se dibuja a −0,2 m.
- En la orilla, todo lo que no es arena acaba en pared recta (muelles y rocas); la arena baja en rampa hasta el fondo.
- Las calles que siguen fuera del término se cortan en el borde de la última tesela. En el juego, ahí hay una pared que no se ve.
- El servicio del IGN da las alturas redondeadas al metro. `mosaico.py` busca la superficie más suave que, redondeada, da lo mismo: en ningún punto se separa más de medio metro de lo publicado.
- `relieve.py` aplica el método de Santander, por mínimos cuadrados: cada calle es llana de acera a acera, las calles con coches suben como mucho un 16 % y cada casa tiene su suelo a una sola cota.
- La Plaça d'Espanya lleva también su relieve, en `territorio/relief.toml`.

## 5. Calles
El IGN publica los ejes, no el ancho ni el sentido.

- **Ancho:** se mide el hueco entre las parcelas del Catastro de los dos lados y se reparte en aceras, aparcamiento y calzada. Con menos de 5,6 m la calle es de plataforma única, sin coches.
- **Sentido:** se toma del dibujo del eje solo en calzadas separadas, ramales y glorietas. Comprobado el 29-12-2026 con los ejes descargados: de 1.016 tramos de calzada separada con la contraria enfrente, 973 (95,8 %) la tienen a la izquierda, como corresponde al circular por la derecha; y las 151 piezas de glorieta con curva medible giran en sentido antihorario.
- Las demás calles son de doble sentido si caben dos coches. **No siempre es así en la realidad.**
- Las marcas viales siguen las medidas de la Norma 8.2-IC.
- 282 cruces llevan semáforo. No están en los datos: se ponen donde una avenida o una calle principal corta a otra calle.

### Puentes y túneles
El IGN da la altura de cada punto del eje, también sobre los puentes. `puentes.py` busca los cruces en los que una calle o una vía pasa a más de 3 m de otra.

- La de abajo se deja con 4,4 m libres. Si no caben, se rebaja su suelo.
- La de arriba lleva tablero, con pretiles y pilas. Donde llega a tierra, el suelo se ajusta a su altura.
- Un cruce a más de 12 m de hondo es un túnel. Hay dos, los de la Ma-1 en Son Vida, de 189 y 206 m.
- El dato falla de tres maneras, y se corrige con el relieve: alturas en línea recta de punta a punta, calles de abajo con la altura del puente (solo se busca en autovías) y viaductos largos dados a ras de tierra.
- Salen 144 tramos elevados, en 104 tableros. Dos cruces con el metro se dejan como están: va bajo tierra.

## 6. Edificios
- 56.444 edificios, con sus cuerpos, plantas, uso y año del Catastro.
- En 44.850 se puede entrar: todos menos las naves, las ruinas y los de más de 60 m de lado. Al acercarse, se convierten en casas que se recorren y se rompen. Las hace el mismo generador que las de `parcels/`, con su interior inventado.
- El Catastro da plantas, no metros. Comprobado el 29-12-2026 con las alturas medidas por el IGN: en los cuerpos de 1 a 13 plantas, la mediana medida va de 2,7 a 4 m por planta.
- 336 edificios grandes miden bastante más de lo que dicen sus plantas: la Catedral consta con una y su nave pasa de 40 m. Esos toman la altura medida, repartida por cuerpos (`a_su_alto`, en `casas.py`).
- El estilo y el color de cada fachada salen del año, las plantas y el uso. No son los reales.
- Unos pocos lugares llevan dibujo propio: Catedral, Llotja, Bellver, Almudaina, terminal del aeropuerto, Son Moix y naves del puerto. Se eligen por su referencia catastral en los `[[landmark]]` de `municipio.toml`. No se entra en ellos ni se rompen.

## 7. Suelo, árboles y mobiliario
- Fuera de las parcelas urbanas, el suelo es el del SIOSE: labrado, pasto, matorral, bosque, arena o roca.
- Los árboles están donde el modelo de vegetación del IGN tiene altura, y miden lo que dice. La especie no viene en los datos: se elige según el sitio.
- Los muelles son de hormigón y no llevan árboles: lo que ahí tiene altura son barcos, grúas y contenedores.
- Farolas, bancos, papeleras, contenedores, coches aparcados y tapias se colocan con reglas, no con datos.

## 8. Ficheros que se escriben
| Fichero | Contenido |
| :--- | :--- |
| `r_*.pal` | Teselas, en grupos: suelo, casas, árboles, mobiliario, tapias y paseos |
| `a_*.zst` | Alturas, cada 2 m |
| `lejos.zst` | Relieve y color del suelo para verlo de lejos |
| `viario.zst` | Calles y cruces para el tráfico |
| `puentes.zst` | Tableros, pretiles y pilas |
| `tuneles.toml` | Los túneles |
| `relief.toml` | Relieve de la plaza |
| `municipio.toml` | A mano: coches, gente, mar, calles de la plaza que siguen fuera, edificios con dibujo propio y barcos |

El formato lo lee [`crates/city_proto/src/territory.rs`](../../../crates/city_proto/src/territory.rs).

## 9. Lo que no está en los datos
- Aspecto de las fachadas, interiores y forma de las cubiertas.
- Sentidos únicos, semáforos, señales y mobiliario.
