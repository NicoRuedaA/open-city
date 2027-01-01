# Open City Montuïri: el campo con su color y los monumentos medidos en fotos

Fecha: 31/12/2026

Montuïri se hizo con los programas de Manacor y las piezas de Algaida. Este cuaderno cuenta lo nuevo: medir un edificio cuadrando fotos con el Catastro, dar a cada finca el color que tiene y corregir los datos oficiales donde fallan.

Las órdenes para rehacerla están en [`tools/ciudades/montuiri/LEEME.md`](../../tools/ciudades/montuiri/LEEME.md).

## Índice
1. [Resultado y fuentes](#1-resultado-y-fuentes)
2. [Qué se aprovechó y qué se rehízo](#2-qué-se-aprovechó-y-qué-se-rehízo)
3. [Medir con fotos](#3-medir-con-fotos)
4. [Lo que hubo que añadir al juego y a los programas](#4-lo-que-hubo-que-añadir-al-juego-y-a-los-programas)
5. [Lo descartado](#5-lo-descartado)
6. [Errores y solución](#6-errores-y-solución)
7. [Pendiente](#7-pendiente)

## 1. Resultado y fuentes
El término entero a tamaño real, con sus cuestas.

| Qué | Cuánto |
| :--- | :--- |
| Cuadrados de 256 m | 709 |
| Edificios que se levantan | 3.290, y aparte los que llevan modelo propio |
| Calles | 1.592 tramos; 509 con tráfico. Ningún semáforo ni túnel |
| Árboles | 317.636 |
| Modelos propios | 22 |

Las fuentes son las de Manacor y Algaida: Catastro e IGN, bajados el 30-12-2026, sin nada de OpenStreetMap. Aquí, además, **se mide el color de la foto aérea del IGN**. Al juego llega qué suelo es cada finca, nunca la imagen. Las fotos de los edificios solo se miraron.

## 2. Qué se aprovechó y qué se rehízo
- **Los programas del municipio y `obra.py`**, tal cual. Lo que faltaba se añadió como opciones de `datos.toml`, no como programas aparte.
- **Lo que Algaida tenía para ella sola pasó a ser de todas**: `molino.py`, `nichos.py`, `escena.py` y `plantas.py`, en `tools/ciudades/`. Algaida se rehízo con ellos y se comparó con sus vistas guardadas.

## 3. Medir con fotos
El Catastro da la planta, y el láser, una altura cada 2,5 m. Con eso no salen ni los huecos ni los peldaños. Lo que funcionó:

- **Cuadrar varias fotos a la vez con la planta.** Se marcan en cada foto esquinas que están en el Catastro y se busca desde dónde se hizo. Con una sola foto, un error en el sitio de la cámara se convierte en un error de medida; con cuatro a la vez, no.
- **Comprobar qué pared se ve.** La esquina que parece el final de la fachada puede ser la de la casa de detrás. Se traza la línea desde la cámara y se mira qué corta antes. Así se vio que la fachada de la iglesia era más corta de lo que parecía.
- **Usar el pueblo entero contra el cielo.** Con una foto hecha desde el campo, y sabiendo ya dónde estaba la cámara, sale la altura de cinco molinos y de la torre.
- **Medir por la sombra** en la foto aérea lo que no está en ningún dato: el pabellón y los focos.
- **Contar peldaños** para los desniveles de una plaza. El relieve del IGN los redondea.

## 4. Lo que hubo que añadir al juego y a los programas

| Qué | Dónde |
| :--- | :--- |
| Cada finca, del color que tiene: tierra arada, rastrojo, tierra caliza o hierba | `field_colours`, y `municipio/campos.py` |
| Los bosques, cerrados como en la foto | `tupe`, en `mosaico.py`, y `arboles`, en `tesela.py` |
| Los caminos de tierra, claros o pardos | `caminos`, en `campos.py` |
| Explanadas a su altura exacta, con escalones | `levels` |
| Sitios sin edificio en el Catastro en los que va un modelo | `own_sites` |
| Muros de mampostería vista, con las esquinas de sillar | `village_walls`, y los tonos `mamposteria` y `mamposteria_gris` de `FacadeTone` |
| Las casas que se reconocen en una foto, de su tono | `seen_tones` |
| Calles de losas claras, en hiladas rectas | `pale_slabs`, en `municipio.toml` |
| Tejados a dos aguas con su hastial | `city_procgen/src/imported/gable.rs` |
| Un grupo de piezas sobre un suelo que pone un modelo | `floor`, en `scenery/` |
| Faroles de pared en las calles estrechas, con doce luces que van a los más cercanos | `faroles`, en `tesela.py`, y `light_lamps`, en `city_app/src/territory.rs` |
| Los faroles de un modelo se encienden solos | `luces`, en `obra.py` y `escena.py` |

## 5. Lo descartado
- **Poner la foto aérea en el suelo.** Se ve borrosa a pie de calle, lleva las sombras pintadas y no pega con el resto de ciudades.
- **Creer la altura del láser sin más.** Alrededor de es Tres Creus todas las casas salían de 9 a 12 m más altas. `fallo_del_laser`, en `casas.py`, lo nota porque les pasa a todas las vecinas a la vez.
- **Elegir la calle de piedra por el nombre.** Se distingue en la foto aérea: la piedra tira a ocre y el asfalto viejo es gris.
- **Un contorno amplio en `own_sites`.** Quita también los árboles de alrededor, que están medidos. Mejor ceñido a lo que se construye.
- **Bosques de pinos altos en todas partes.** El monte bajo de aquí es de encina y acebuche. Los pinos quedan donde el IGN da pinar o el árbol pasa de 9 m.
- **Nombres y marcas reales.** Los rótulos y las tiendas son inventados.

## 6. Errores y solución

| Qué pasó | Por qué | Solución |
| :--- | :--- | :--- |
| La escuela se había modelado como si fuera el pabellón | Un edificio grande cerca de un nombre del mapa no es ese edificio. El pabellón no está en el Catastro | Comparar el dato con la foto aérea antes de modelar. La escuela la hace ahora el generador |
| El polideportivo no se veía | `scenery/` solo se carga en los distritos que están en `city.toml` | Añadir el distrito, con su `streets/dX_Z.toml` |
| La plaza salía en rampa, sin escalones | El relieve del IGN tiene un punto cada 2 m y se rellena debajo de los edificios | `levels` |
| Tras cambiar `levels`, el suelo seguía igual | `--repite` aprovecha también el relieve anterior | No usar `--repite` si cambia algo del relieve o de los modelos propios |
| Una opción nueva de `datos.toml` no hacía nada | Estaba escrita debajo de una `[tabla]`, y se la quedaba ella | Las opciones sueltas, siempre antes de la primera tabla |
| Casas flotando o calles torcidas junto a una cuesta fuerte | La casa tiraba de la calle para ponerla a su altura | Las calles pesan más, cada casa lleva una sola base y, si da a dos calles, la puerta va en la de arriba |
| Un modelo hundido, a la altura de la calle de atrás | Tomaba el suelo de la calle equivocada | `levels` debajo del edificio |
| Las mesas y las macetas, medio enterradas en la terraza | Se apoyaban en el terreno, 10 cm por debajo del suelo del modelo | `floor` en su grupo |
| El suelo de Son Fornés, rojo; luego, casi blanco | La grava del juego es parda y la caliza de allí es clara | Se mide en la foto (`SUELTOS`) y se bajó el tono de la tierra clara |
| El bosque de Son Fornés, ralo | El láser no da la mata baja, y solo se plantaba la copa más alta de cada sitio | `tupe` añade lo que la foto enseña verde oscuro, y en el bosque cerrado las copas se tocan |
| Dos pasos de cebra, uno encima de otro | Se miraba la distancia entre sus centros, y en dos calles que se juntan de lado se cruzan por la punta | Se compara la franja entera |
| La roca del Fraret parecía tallada | Cada triángulo llevaba su propia luz | La luz pasa de un punto a otro (`pena`, en `piedra.py`) |
| De noche, las calles a oscuras y la plaza como un estadio | Una farola necesita acera, y aquí no hay. Las luces de la plaza llevaban la fuerza de una farola de 7 m, puesta a 3 | Faroles de pared y luces más flojas. **Mirar siempre también de noche y con lluvia** |
| La piscina brillaba de noche | Usaba el agua de las fuentes, que lleva focos en el fondo | `look = "pool"` |
| Una piscina repetida junto a la ermita | Se modeló sin mirar que el Catastro ya la daba | Antes de modelar algo suelto, dibujar la zona con `mira.py` |
| Los colores de Blender no eran los del juego | El juego divide cada textura por su color medio y expone más | El color se decide en el juego |
| Se perdieron las ayudas de una tarde | Estaban en `/tmp`, y el ordenador se reinició | Todo lo de trabajo, en `~/.cache/open-city-<ciudad>` |

Fuentes que engañan:
- El Catastro no tiene el pabellón, la piscina municipal ni el edificio nuevo de Can Ferrando.
- Da los molinos como un cuerpo redondo dentro de una casa. Es la manera de encontrarlos.
- Para saber cómo se llama un sitio, el mapa topográfico del IGN. El Catastro no trae nombres.

## 7. Pendiente
- **Jugarlo a mano.** Lo han recorrido pruebas automáticas.
- En los monumentos no se entra. En las casas, sí.
- **Sin rehacer con los arreglos del 1-1-2027** para casas en cuesta ([cuaderno de Palma](palma.md), apartado 8). En 357 de las 3.096 casas en las que se entra asoma más de 5 cm de suelo de la calle.
- Las fachadas de las casas son del estilo del pueblo, no las suyas. Solo son reales las de la plaça Major.
- No se encontró dónde está el Pou del Rei, y no se ha puesto.
- Las posesiones del campo (Son Collell, Meià, Sabó…) llevan casas del generador, no su forma.
- El bosque de cerca sigue siendo más limpio que el de verdad: no hay matas bajas entre los árboles.
- Tras un salto de unos 10 km, el suelo sale a veces con otra textura. Es un fallo del juego, no de este mapa: está en la [hoja de ruta](../06_HOJA_DE_RUTA.md), apartado 12.
- Los umbrales de color del campo (124 y 146) salen de las fincas de Montuïri. En otra ciudad hay que volver a mirarlos.
- **Palma, Manacor y Algaida no usan** `field_colours`: basta con ponerlo en su `datos.toml` y rehacerlas.
- **Antes de medir la fluidez, mirar qué más corre** (`uptime`): con las pruebas de otra sesión en marcha, el pueblo bajaba de 67 a 16 imágenes por segundo.

**Fluidez.** Sin ventana, en una RTX 4060, el segundo más lento a 20 m/s:

| Sitio | Imágenes por segundo |
| :--- | :--- |
| Centro, con la iglesia | 70 |
| Molí d'en Gospet | 74 |
| Entrada de levante, avenida des Dau | 74 |
| Plaça Vella | 79 |
| Molinar, molinos del sur | 87 |
| Molinar, es Tres Creus y Can Nofre | 88 |
| Molí des Fraret | 92 |
| Ermita de Sant Miquel | 92 |
| Molinar, el último molino | 94 |
| Torre del molí des Velar | 96 |
| Cementerio | 98 |
| Plaça Vella, lado de poniente | 99 |
| Polideportivo | 108 |
| Son Fornés | 120 |

Ningún fotograma pasó de 33 ms. Parado en el centro son 82. Medido con los faroles de pared puestos y de día; de noche no se ha medido.
