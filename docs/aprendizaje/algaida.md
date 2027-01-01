# Open City Algaida: un municipio de pueblo, con sus monumentos

Fecha: 30/12/2026

Algaida se hizo con los programas de Manacor y con lo aprendido en sus dos vueltas, para no repetirlas. Este cuaderno cuenta qué faltaba para que un pueblo pareciera un pueblo y no una ciudad pequeña, y cómo se modelaron de una vez diez sitios reales.

Las órdenes para rehacerla están en [`tools/ciudades/algaida/LEEME.md`](../../tools/ciudades/algaida/LEEME.md).

## Índice
1. [Resultado y fuentes](#1-resultado-y-fuentes)
2. [Qué se aprovechó y qué se rehízo](#2-qué-se-aprovechó-y-qué-se-rehízo)
3. [Cómo se hizo, paso a paso](#3-cómo-se-hizo-paso-a-paso)
4. [Lo que hubo que añadir al juego y a los programas](#4-lo-que-hubo-que-añadir-al-juego-y-a-los-programas)
5. [Lo descartado](#5-lo-descartado)
6. [Errores y solución](#6-errores-y-solución)
7. [Pendiente](#7-pendiente)

## 1. Resultado y fuentes
El término entero a tamaño real, con sus cuestas: Algaida, Pina, Randa, el Puig de Randa y el campo.

| Qué | Cuánto |
| :--- | :--- |
| Cuadrados de 256 m | 1.477 |
| Edificios que se levantan | 7.225, y aparte los que llevan modelo propio |
| Calles | 2.469 tramos; 809 con tráfico. Ningún semáforo ni túnel |
| Árboles | 422.000, donde los ve el láser del IGN |
| Sitios con modelo propio | 10, y el parterre de sa Plaça |

Las fuentes son las de Manacor: Catastro e IGN, bajados el 30-12-2026, sin nada de OpenStreetMap. Las fotos solo se miraron.

## 2. Qué se aprovechó y qué se rehízo
- **Los programas del municipio**, con los arreglos de la segunda vuelta de Manacor puestos desde el principio.
- **Las piezas para modelar** pasaron de un programa por edificio a [`tools/ciudades/obra.py`](../../tools/ciudades/obra.py): muros con huecos, arcos, tejados de teja, torres, tapias y suelos que siguen la cuesta. Con ellas cada modelo es un programa corto. Los molinos, los cementerios y lo que se pone en las plazas también son ya de todas las ciudades (`molino.py`, `nichos.py` y `escena.py`). `dolors.py`, el de Manacor, es anterior y no las usa.
- **Un solo programa escribe todo lo que va en las plazas** (`monumentos.py`), así que se puede borrar `scenery/` y sale igual.

## 3. Cómo se hizo, paso a paso
1. Se buscaron los edificios singulares en el Catastro, se midieron con `reconstructor` y se miraron en fotos libres.
2. Se generó el municipio y se comparó con la foto aérea, poniendo una al lado de la otra con las coordenadas del juego encima. **Es lo que más errores ha encontrado.**
3. Se hicieron los modelos, cada uno en su propio eje, y se miraron en Blender antes que en el juego.
4. Se sacaron imágenes del juego a pie de calle, desde el aire y con lluvia, y se corrigió lo que cantaba.
5. Se pasó `OC_PRUEBA=municipio` por siete sitios.

## 4. Lo que hubo que añadir al juego y a los programas

| Qué | Dónde |
| :--- | :--- |
| Fachada `pueblo`: portal de medio punto, cochera, ventanas con persiana también en el bajo y sin molduras | `city_procgen/src/imported/palma.rs` |
| Los distritos sin calles van todos con la red de tráfico del municipio | `networks`, en `city_proto/src/city.rs` |
| El relieve de toda Mallorca alrededor (`horizonte.zst`, 80 KB), y la vista llega a 60 km | `around`, en `city_render/src/territory/ground.rs`, y `municipio/horizonte.py` |
| `village`, `shopping`, `dry_gardens`, `squares`, `land_cover` y varios `old_town` en `datos.toml` | [`municipio/LEEME.md`](../../tools/ciudades/municipio/LEEME.md) |

## 5. Lo descartado
- **Dejar las fachadas de Palma.** Ponen escaparate en toda casa de más de 3,5 m de ancho. En Algaida salían calles enteras de tiendas.
- **Enlosar las calles estrechas**, como en Palma. En la foto aérea son de asfalto con un hilo de acera. Solo es de piedra la calle ancha del centro.
- **Subir los suelos de los modelos** para que no los tapara el terreno. El protagonista habría andado hundido hasta los tobillos. Se corrigió el suelo de debajo (`land_cover`).
- **La capilla de Castellitx.** No se ha podido asegurar qué edificio del Catastro es. Está como una casa más.
- **La cruz de término.** No se sabe dónde ponerla con los datos que hay.
- **Nombres y marcas reales.** El horno de vidrio va sin nombre y los rótulos son inventados.

## 6. Errores y solución

| Qué pasó | Por qué | Solución |
| :--- | :--- | :--- |
| En Pina, Randa y Cura no había tráfico ni policía | Cada distrito sin calles se quedaba con una red vacía para él solo. Con un único distrito, como en Manacor, no se nota | Van juntos en la red del municipio. Hay una prueba. **Mirarlo siempre con `OC_PRUEBA=municipio` en cada distrito, no solo en el centro** |
| Desde Cura, Algaida parecía una isla: a 10 km se acababa el terreno y empezaba el mar | El relieve lejano solo cubre el recuadro del municipio. En una ciudad con costa casi no se nota | `horizon`, en `datos.toml`: el resto de Mallorca, con Tramuntana al fondo. **Mirar siempre desde el punto más alto hacia los cuatro lados** |
| La parroquia, rodeada de asfalto y pasos de cebra; la plaza de Pina, un prado con tapia | Los datos no dicen qué es una plaza: es un hueco entre casas | Se dibuja su contorno en `squares`: dentro no hay asfalto, coches ni césped |
| Los suelos de los cementerios y del óvalo no se veían | El Catastro los da por edificios, y el suelo de una parcela va 15 cm más alto que el terreno | `land_cover` les pone grava o pasto debajo |
| Corrales de césped verde en un pueblo de secano | La regla venía de los jardines de Palma | `dry_gardens` |
| Paredes de piedra seca en medio de sa Plaça | Una carretera es una parcela del campo también donde cruza el pueblo | No se ponen dentro de lo urbano |
| Un árbol de 17 m delante de la iglesia de Pina | El láser toma las torres por copas, y a veces a más de 5 m del edificio | A menos de 12 m de un modelo propio no hay árboles de más de 14 m |
| Varias cámaras de `vistas.json` caían dentro de una casa | Se pusieron leyendo el mapa a ojo | Sacar el eje de la calle con `mira.py` y su altura con el relieve |
| Dos quioscos, uno encima de otro | El juego ya dibuja el de una tienda de prensa | No poner la pieza `kiosk` en su sitio |
| `mira.py` se cerraba con la fachada nueva | Tiene un color por estilo | Un estilo nuevo pide también su color allí |
| Cura iba a 23 imágenes por segundo | Otro programa del ordenador ocupaba la máquina en ese momento | Repetida sola, 97. **Antes de creerse una medida mala, mirar qué más está en marcha** |

Fuentes que engañan:
- El eje de la calle del IGN pasa a unos 5 m de su sitio junto a la iglesia de Randa.
- La planta de Sant Honorat del Catastro está girada unos 6° respecto a la foto aérea; la del óvalo, 7,65°.

## 7. Pendiente
- **Jugarlo a mano.** Lo han recorrido pruebas automáticas. No se ha probado a entrar andando en cada recinto (los cementerios, el patio de Cura, la ermita).
- La portada de la parroquia, la de Randa y la fachada de Pina se hicieron con descripciones, no con fotos de frente.
- En los monumentos no se entra. En las casas, sí.
- **Sin rehacer con los arreglos del 1-1-2027** para casas en cuesta ([cuaderno de Palma](palma.md), apartado 8). En 149 de las 6.877 casas en las que se entra asoma más de 5 cm de suelo de la calle.
- Las casas llevan el estilo del pueblo, no su fachada real. No hay ninguna casa con muro de mampostería vista, que es común en Algaida: ya se puede, con `village_walls` en su `datos.toml`, como en Montuïri.
- Las tiendas y los encargos están todos en el centro de Algaida.
- De lejos, el campo de alrededor del municipio lleva un color por altura y cuesta, no por lo que hay. No tiene casas.
- `OC_PRUEBA=cuestas` no funciona en una ciudad hecha solo de municipio: dice que no tiene cuestas.
- **Palma y Manacor siguen sin horizonte**: basta con poner `horizon` en su `datos.toml` y lanzar `horizonte.py`. No se ha hecho aquí.
- **Al juntar la rama de Manacor**: hay 15 archivos cuyos arreglos están copiados de allí, y pasar `dolors.py` a `obra.py`.

**Fluidez.** Sin ventana, en una RTX 4060, el segundo más lento a 20 m/s:

| Centro | sa Plaça | Pina | Randa | Cura | Cementerio | Horno de vidrio |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| 66 | 66 | 77 | 98 | 115 | 90 | 109 |

Centro y sa Plaça están medidos con los faroles de pared; Pina y Cura, con el horizonte pero sin faroles; los demás, antes de los dos. En el centro, parado, son 75.
