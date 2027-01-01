# Open City Sant Joan: dos pueblos a la vez y casas grandes en cuesta

Fecha: 31/12/2026

Sant Joan y [Vilafranca de Bonany](vilafranca_de_bonany.md) se hicieron juntas, con los programas y las piezas de Montuïri. Este cuaderno cuenta lo nuevo y lo que vale para las dos.

Las órdenes para rehacerla están en [`tools/ciudades/sant_joan/LEEME.md`](../../tools/ciudades/sant_joan/LEEME.md).

## Índice
1. [Resultado y fuentes](#1-resultado-y-fuentes)
2. [Qué se aprovechó](#2-qué-se-aprovechó)
3. [Lo que más tiempo ahorró](#3-lo-que-más-tiempo-ahorró)
4. [Lo descartado](#4-lo-descartado)
5. [Errores y solución](#5-errores-y-solución)
6. [Pendiente](#6-pendiente)

## 1. Resultado y fuentes
El término entero a tamaño real, con sus cuestas.

| Qué | Cuánto |
| :--- | :--- |
| Cuadrados de 256 m | 675 |
| Edificios que se levantan | 2.855, y aparte los que llevan modelo propio |
| Calles | 1.501 tramos |
| Árboles | 351.260 |
| Modelos propios | 10 |

Las fuentes son las de Montuïri: Catastro e IGN, sin nada de OpenStreetMap. Las fotos de los edificios solo se miraron.

## 2. Qué se aprovechó
- **Los programas del municipio**, con todas las opciones de Montuïri: `field_colours`, `levels`, `own_sites`, `village_walls`.
- **Lo que Montuïri tenía para ella sola pasó a ser de todas**: `calle.py` y `piedra.py`, en `tools/ciudades/`. Se añadieron `deporte.py` (pistas y campos) y `figura.py` (figuras de piedra). Los modelos de Montuïri se rehicieron con ellos y salieron iguales.
- Los umbrales de color del campo (124 y 146) valen también aquí. Se comprobó comparando un cuadrado de 1,2 km con la foto aérea.

## 3. Lo que más tiempo ahorró
- **La foto aérea girada en los ejes del edificio, con una rejilla de metros y la planta del Catastro encima.** Se leen de ella tejados, patios, pistas y tumbas ya en las medidas del modelo.
- **Dibujar el pueblo desde arriba con `mira.py` y una rejilla** para elegir dónde se empieza, las tiendas, la carrera y las cámaras. Una cámara puesta de memoria cae dentro de una casa o detrás de un árbol.
- **Cuadrar una sola foto** con la planta sirve si se fija la altura de los ojos de quien la hizo. Si no, el sitio de la cámara baila.
- **Mirar el suelo en cada cuerpo de una casa grande.** Los granjas de Els Calderers y Sant Martí están hasta 2,7 m por encima o por debajo del patio. Cada cuerpo lleva su altura.

## 4. Lo descartado
- **Sant Nofre, el monumento a fra Lluís Jaume, el pozo de Son Pere Jaume y el talaiot de Son Pou Vell.** Sin fotos libres bastantes o sin sitio seguro. No se han puesto.
- **Quitar las piscinas del Catastro dentro de los sitios con modelo.** Se probó y borraba la piscina municipal de Vilafranca, que es buena.

## 5. Errores y solución

| Qué pasó | Por qué | Solución |
| :--- | :--- | :--- |
| Junto a las casas en cuesta se veía el vacío por debajo del borde del suelo | El canto del bordillo iba recto entre sus dos puntas, a veces a 30 m una de otra, y el terreno se abombaba en medio | El canto sigue la cuesta (`along`, en `city_render/src/territory/ground.rs`). Vale para todas las ciudades, sin rehacerlas |
| El cerro del molino blanco, cubierto de losas | Un suelo corregido en `land_cover` no valía dentro del pueblo: lo público salía siempre de acera | `land_cover` manda también allí (`genera.py`) |
| Una franja de agua fuera del estanque de Els Calderers | El IGN da dos láminas de agua, y el modelo solo tapaba una y media | El estanque llega hasta donde acaba la segunda |
| El programa de los datos fallaba y `rehaz.py` acababa bien, sin monumentos | `datos.toml` no tenía aún `own_programs` | Mirar en el registro que sale `monumentos.py` y que existe `scenery/` |
| Las enredaderas parecían confeti | Pocas hojas, pequeñas y muy separadas de la pared | El doble de hojas, más grandes y pegadas |
| Un nombre de zona con guion bajo rompía `lee.py` | Partía el nombre del archivo por el primer guion | Se parte por el último |
| Un seto no entraba en el juego | El tono «red» no existe | Valen `green`, `dark`, `silver` y `lime` |

## 6. Pendiente
- **Jugarlo a mano.** Lo han recorrido pruebas automáticas.
- En los monumentos no se entra. En las casas, sí.
- **Sin rehacer con los arreglos del 1-1-2027** para casas en cuesta ([cuaderno de Palma](palma.md), apartado 8). En 229 de las 2.775 casas en las que se entra asoma más de 5 cm de suelo de la calle.
- Las fachadas de las casas son del estilo del pueblo, no las suyas.
- Els Calderers: en la foto aérea hay árboles entre las dos láminas de agua. Aquí es un solo estanque.
- Montuïri y Algaida no se han rehecho con el cambio de `land_cover`. Si se rehacen, sus suelos corregidos dentro del pueblo pueden cambiar.

**Fluidez.** Sin ventana, en una RTX 4060, el segundo más lento de cada sitio, de día:

| Sitio | A 20 m/s | Parado, mirando alrededor |
| :--- | :--- | :--- |
| Entrada de levante | 71 | 86 |
| Plaza del Centre Catòlic | 78 | 81 |
| Molí de sa Torre Tronca | 81 | 84 |
| Consolació | 81 | 96 |
| Molí d'en Martí Gran | 84 | 63 |
| Molí blanc | 85 | 91 |
| Polideportivo | 85 | 85 |
| Molí des Mirador | 87 | 75 |
| Ensanche | 93 | 94 |
| Els Calderers | 103 | 99 |

Ningún fotograma pasó de 33 ms ni faltó suelo.
