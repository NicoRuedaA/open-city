# Un municipio entero con datos oficiales

Estos programas leen el Catastro y el IGN y escriben el término municipal de una ciudad: `ciudades/<ciudad>/territorio`. Son los mismos para todas. Lo propio de cada una va en su `tools/ciudades/<ciudad>/datos.toml`.

| Ciudad | Sus números | Qué tiene de particular |
| :--- | :--- | :--- |
| Palma | [palma/LEEME.md](../palma/LEEME.md) | Va girada y rodea una plaza dibujada a mano; Cabrera, acercada |
| Manacor | [manacor/LEEME.md](../manacor/LEEME.md) | Sin girar y sin nada dibujado a mano: solo la iglesia tiene modelo propio |
| Algaida | [algaida/LEEME.md](../algaida/LEEME.md) | Un pueblo: casas de portal y ventanas, calles estrechas de asfalto y diez sitios con modelo propio |
| Montuïri | [montuiri/LEEME.md](../montuiri/LEEME.md) | Un pueblo de piedra en un cerro: el campo del color que tiene y las plazas con sus escalones |
| Sant Joan | [sant_joan/LEEME.md](../sant_joan/LEEME.md) | Un pueblo con cuatro molinos, un santuario en su cerro y una casa señorial en el campo |
| Vilafranca de Bonany | [vilafranca_de_bonany/LEEME.md](../vilafranca_de_bonany/LEEME.md) | Un pueblo de calles rectas en el llano, con iglesia de cúpula y polideportivo |

## Índice
1. [Rehacer una ciudad](#1-rehacer-una-ciudad)
2. [Hacer otra](#2-hacer-otra)
3. [Fuentes](#3-fuentes)
4. [Relieve](#4-relieve)
5. [Calles](#5-calles)
6. [Edificios](#6-edificios)
7. [Suelo, árboles y mobiliario](#7-suelo-árboles-y-mobiliario)
8. [Ficheros que se escriben](#8-ficheros-que-se-escriben)
9. [Lo que no está en los datos](#9-lo-que-no-está-en-los-datos)

## 1. Rehacer una ciudad
```bash
python3 tools/ciudades/municipio/rehaz.py manacor --hilos 6
cargo comprobar manacor
```

La orden lo hace todo: prepara un Python con lo que necesita, baja los datos, los lee y escribe la ciudad. Lo deja todo en `~/.cache/open-city-<ciudad>` y no vuelve a bajar lo que ya está. Con los mismos datos sale siempre lo mismo.

- `--hilos` es cuántos trabajos hace a la vez. Con 6, Palma llega a ocupar 15 GB de memoria; con 4, menos, a cambio de tardar más.
- **Si solo han cambiado los programas que dibujan** (`genera.py` y los que usa), no hace falta la orden entera. Bastan `genera.py` y los programas propios de la ciudad: `~/.cache/open-city-<ciudad>/venv/bin/python -I tools/ciudades/municipio/genera.py <ciudad> ~/.cache/open-city-<ciudad>/{datos,trabajo} ciudades/<ciudad> --hilos 6`.
- `--repite` aprovecha la preparación y el relieve de la vez anterior. **No sirve si has cambiado `levels`, los modelos propios o algo del relieve.**
- `--solo x0,z0,x1,z1` rehace unas pocas teselas. **Borra las demás del destino**: úsalo con `genera.py` y una copia de la ciudad. `mira.py` las dibuja desde arriba sin abrir el juego.

| Archivo | Qué hace |
| :--- | :--- |
| `rehaz.py` | Todo lo de abajo, en orden, y los modelos propios de la ciudad |
| `marco.py` | Lee `datos.toml` y pasa de las coordenadas oficiales a las del juego |
| `descarga.py` | Baja los datos |
| `lee.py` | Lee los GML y las capas y los deja en un fichero de trabajo |
| `alturas.py`, `mosaico.py` | Juntan las alturas y la vegetación en rejillas de 2 m |
| `genera.py` | Escribe la ciudad, con los que siguen |
| `calles.py` | Anchos, carriles, sentidos y cruces |
| `casas.py` | Volúmenes, estilo de fachada y reparto en parcelas |
| `puentes.py` | Qué calle pasa por encima de cuál, los tableros y los túneles |
| `relieve.py` | El suelo con cuestas por el que se anda y se conduce |
| `superficies.py` | De qué es el suelo en cada sitio, y las marcas viales |
| `campos.py` | De qué es cada finca y cada camino, por su color en la foto aérea |
| `tesela.py` | Contenido de cada tesela y cómo se escribe |
| `horizonte.py` | La isla o la comarca de alrededor, para que no parezca que el municipio está en medio del mar |
| `mira.py` | Dibuja un trozo para revisarlo. Al lado de la foto aérea del IGN, es lo que más errores enseña |

**No se edita a mano** nada de `territorio/`, salvo `municipio.toml`.

## 2. Hacer otra
1. **Copia `manacor/datos.toml`** en `tools/ciudades/<ciudad>/` y cambia sus números.
2. **Escribe `ciudades/<ciudad>/city.toml` y `territorio/municipio.toml`**, también con los de Manacor delante ([docs/CIUDADES.md](../../../docs/CIUDADES.md), apartado 14).
3. **Lanza la orden** de arriba.

| En `datos.toml` | Qué es |
| :--- | :--- |
| `cadastre`, `cadastre_name` | Código del Catastro y nombre de su carpeta. Se busca en `https://www.catastro.hacienda.gob.es/INSPIRE/buildings/ES.SDGC.BU.atom.xml`. No es el código postal ni el del INE |
| `national_code` | Código del término en el IGN: `34`, comunidad, provincia y municipio del INE |
| `epsg` | Sistema de coordenadas: 25829, 25830 o 25831, según la zona |
| `horizon` | Recuadro de lo que se ve alrededor, en longitud y latitud. Sin él, solo hay mar. **Ponlo siempre en un municipio de interior** |
| `[areas]` | Recuadros que se bajan, en longitud y latitud. Que sobre un poco por cada lado |
| `[frame]` | `real` cae en `game`; `turn_deg`, lo que gira todo; `tiles`, las teselas que cubre la rejilla |
| `old_town` | Contorno del casco antiguo, o varios: sus casas viejas llevan otra fachada |
| `squares` | Contornos de las plazas y calles de piedra. Dentro no hay asfalto, coches ni césped, y una parcela sin casa es plaza |
| `village` | Con `true`, las casas de hasta tres plantas llevan portal y ventanas en vez de tiendas, y las calles estrechas son de asfalto con un hilo de acera |
| `shopping` | En un pueblo, círculos `[este, norte, radio]` en los que la mitad de las casas tienen tienda |
| `dry_gardens` | Con `true`, los corrales y huertos son de hierba seca, no de césped |
| `land_cover` | Suelos corregidos a mano, `{ code, outline }`, donde el dato no dice lo que hay, también en lo público de un pueblo. Los códigos están en `COBERTURA`, en `superficies.py` |
| `village_walls` | En un pueblo, los tonos de los muros: `old`, los de antes de 1960, y `new`. Un tono repetido sale más veces |
| `seen_tones` | El tono de una casa que se ha visto en una foto, por su referencia catastral |
| `field_colours` | Con `true`, se baja la foto aérea y cada finca, patio, camino y bosque toma el suelo que tiene en ella |
| `levels` | Explanadas con su altura en cada esquina, `[este, norte, metros sobre el mar]`: plazas con escalones, terrazas y lo que hay debajo de un modelo. Manda la primera |
| `own_sites` | Contornos de los sitios con modelo propio que el Catastro no da por edificio: quita los árboles, el mobiliario y las paredes de dentro. **Cíñelo a lo que se construye** |
| `own_models`, `own_programs` | Edificios que llevan modelo propio: se les prepara el sitio y no se levantan. Y los programas que hacen esos modelos |
| `[plaza]`, `[far_island]` | Un distrito dibujado a mano y una isla que se acerca. Solo los usa Palma |

## 3. Fuentes
No se usa OpenStreetMap. De la foto aérea solo se mide el color, y solo con `field_colours`: la imagen no llega al juego.

| Qué | De dónde | Condiciones |
| :--- | :--- | :--- |
| Edificios (huella, plantas, uso y año), parcelas y direcciones | Catastro INSPIRE: `A.ES.SDGC.BU`, `.CP` y `.AD` | Reutilizable citando a la Dirección General del Catastro |
| Ejes de las calles y carreteras, vías de tren, aeropuerto, puerto, costa y agua | IGN, `api-features.idee.es` | CC BY 4.0 scne.es |
| Ocupación del suelo (SIOSE de Alta Resolución) | IGN, la misma API, `landcoverunit` | CC BY 4.0 scne.es |
| Altura del suelo, un punto cada 2 m | IGN, WCS `wcs-inspire/mdt`, `Elevacion4258_2` | CC BY 4.0 scne.es |
| Altura de lo que rodea el municipio, cada 200 m | IGN, el mismo WCS, `Elevacion4258_200` | CC BY 4.0 scne.es |
| Altura de la vegetación y de los edificios, cada 2,5 m | IGN, WCS `mds`, `mdsn_v025` y `mdsn_e025` | CC BY 4.0 scne.es |
| Límite del término | IGN, `api-features.ign.es` | CC BY 4.0 scne.es |
| Color del suelo, un punto cada 2 m | IGN, foto aérea PNOA, WMS `wms-inspire/pnoa-ma` | CC BY 4.0 scne.es |

Texto que hay que citar, y con `field_colours`, también PNOA: «Datos de edificios: Dirección General del Catastro» y «Obra derivada de MDT02, MDT200, MDSnV2,5, SIOSE AR e IGR-RT, CC-BY 4.0 scne.es».

## 4. Relieve
- La cota 0 es la del IGN: el nivel medio del mar en Alicante. El agua se dibuja a −0,2 m.
- En la orilla, todo lo que no es arena acaba en pared recta (muelles y rocas); la arena baja en rampa hasta el fondo.
- Las calles que siguen fuera del término se cortan en el borde de la última tesela. En el juego, ahí hay una pared que no se ve.
- El servicio del IGN da las alturas redondeadas al metro. `mosaico.py` busca la superficie más suave que, redondeada, da lo mismo. En llano se queda a menos de medio metro de lo publicado; en los cortados casi verticales redondea el borde.
- `relieve.py` aplica el método de Santander, por mínimos cuadrados: cada calle es llana de acera a acera y va a la altura que le da el IGN, y cada casa tiene su suelo a una sola cota. Se intenta que las calles con coches no pasen del 16 %, pero manda el IGN. Las de barrio que suben más de un 30 % en 20 m se quedan sin tráfico, porque un coche no puede con ellas.
- Cada casa lleva una sola base. Si da a dos calles con distinta altura, la puerta va en la de arriba. Con más de 3 m entre las dos, va en la que case con la cubierta medida por el IGN: el Catastro no dice desde cuál cuenta las plantas. Si es la de abajo, en esa casa no se entra, porque la ladera le queda dentro.
- En un pueblo (`village`), la pared que da a la calle de abajo es la parte de atrás, sin puerta ni tiendas. En una ciudad sigue siendo fachada mientras el piso no le quede más de 3 m por encima.
- Detrás de cada pared a la calle, el suelo sigue a esa calle; el resto de la casa, a la de su puerta. Así el desnivel queda dentro de la casa y no en la acera. Si aun así asoma suelo por dentro, el piso sube hasta 35 cm.
- El relieve del IGN redondea los escalones y se rellena debajo de los edificios. Donde importa, se escribe la altura en `levels`.
- Un distrito dibujado a mano lleva también su relieve, en `territorio/relief.toml`.

## 5. Calles
El IGN publica los ejes, no el ancho ni el sentido.

- **Ancho:** se mide el hueco entre las parcelas del Catastro de los dos lados y se reparte en aceras, aparcamiento y calzada. Con menos de 5,6 m la calle es de plataforma única, de piedra y sin coches; con `village`, de asfalto y también sin tráfico.
- **Sentido:** se toma del dibujo del eje solo en calzadas separadas, ramales y glorietas. Comprobado el 29-12-2026 con los ejes de Palma: de 1.016 tramos de calzada separada con la contraria enfrente, 973 (95,8 %) la tienen a la izquierda, como corresponde al circular por la derecha; y las 151 piezas de glorieta con curva medible giran en sentido antihorario.
- Las demás calles son de doble sentido si caben dos coches. **No siempre es así en la realidad.**
- Las marcas viales siguen las medidas de la Norma 8.2-IC.
- Los semáforos no están en los datos: se ponen donde una avenida o una calle principal corta a otra calle.

### Puentes y túneles
El IGN da la altura de cada punto del eje, también sobre los puentes. `puentes.py` busca los cruces en los que una calle o una vía pasa a más de 3 m de otra.

- La de abajo se deja con 4,4 m libres. Si no caben, se rebaja su suelo.
- La de arriba lleva tablero, con pretiles y pilas. Donde llega a tierra, el suelo se ajusta a su altura. Donde otra calle sale de él por un lado, con el suelo a la misma altura, no hay pretil.
- Un cruce a más de 12 m de hondo es un túnel.
- El dato falla de tres maneras, y se corrige con el relieve: alturas en línea recta de punta a punta, calles de abajo con la altura del puente (solo se busca en autovías) y viaductos largos dados a ras de tierra.

## 6. Edificios
- Cada edificio lleva sus cuerpos, plantas, uso y año del Catastro.
- Se puede entrar en todos menos las naves, las ruinas y los de más de 60 m de lado. Al acercarse, se convierten en casas que se recorren y se rompen. Las hace el mismo generador que las de `parcels/`, con su interior inventado.
- El Catastro da plantas, no metros. Comprobado en Palma el 29-12-2026 con las alturas medidas por el IGN: en los cuerpos de 1 a 13 plantas, la mediana medida va de 2,7 a 4 m por planta.
- Algunos edificios grandes miden bastante más de lo que dicen sus plantas: la Catedral de Palma consta con una y su nave pasa de 40 m. Esos toman la altura medida, repartida por cuerpos (`a_su_alto`, en `casas.py`).
- Si a todas las casas de un barrio les sobran más de 5 m, falla el láser, no el Catastro, y se corrige (`fallo_del_laser`, en `casas.py`).
- El estilo y el color de cada fachada salen del año, las plantas y el uso. No son los reales.
- Unos pocos lugares llevan dibujo propio. Se eligen por su referencia catastral en los `[[landmark]]` de `municipio.toml`. No se entra en ellos ni se rompen.

## 7. Suelo, árboles y mobiliario
- Fuera de las parcelas urbanas, el suelo es el del SIOSE: labrado, pasto, matorral, bosque, arena o roca.
- Los árboles están donde el modelo de vegetación del IGN tiene altura, y miden lo que dice. La especie no viene en los datos: se elige según el sitio.
- Con `field_colours`, donde la foto enseña bosque cerrado y el láser no da copa se planta también (`tupe`, en `mosaico.py`), y las copas se tocan.
- Los muelles son de hormigón y no llevan árboles: lo que ahí tiene altura son barcos, grúas y contenedores.
- En las calles sin sitio para una farola van faroles de pared, uno cada 22 m, en fachadas de dos plantas o más (`faroles`, en `tesela.py`).
- Farolas, bancos, papeleras, contenedores, coches aparcados y tapias se colocan con reglas, no con datos.
- Una tapia va por el borde de su parcela. Donde la calzada se mete en la parcela, se echa atrás hasta quedar a 0,45 m del bordillo.
- La gente da la vuelta a cada manzana por la acera, a 1,6 m del bordillo. Donde una casa o una parcela se acerca más, la rodea por fuera. En un callejón con menos de 1,8 m entre tapias no hay recorrido.

## 8. Ficheros que se escriben
| Fichero | Contenido |
| :--- | :--- |
| `r_*.pal` | Teselas, en grupos: suelo, casas, árboles, mobiliario, tapias y paseos |
| `a_*.zst` | Alturas, cada 2 m |
| `lejos.zst` | Relieve y color del suelo para verlo de lejos |
| `horizonte.zst` | Lo que rodea el municipio, cada 256 m; puede faltar |
| `viario.zst` | Calles y cruces para el tráfico |
| `puentes.zst` | Tableros, pretiles y pilas |
| `tuneles.toml` | Los túneles |
| `relief.toml` | Relieve de los distritos a mano; puede faltar |
| `municipio.toml` | A mano: coches, gente, mar, edificios con dibujo propio y barcos |

El formato lo lee [`crates/city_proto/src/territory.rs`](../../../crates/city_proto/src/territory.rs).

## 9. Lo que no está en los datos
- Aspecto de las fachadas, interiores y forma de las cubiertas.
- Sentidos únicos, semáforos, señales y mobiliario.
