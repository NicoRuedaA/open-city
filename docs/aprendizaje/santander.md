# Open City Santander: cómo se construyó una ciudad con los datos de otro mapa

Fecha: 28/12/2026

Santander sale de [vuela-santander-mapas](https://github.com/diegoctal/vuela-santander-mapas), el mapa abierto de Vuela Santander, de diegoctal. A diferencia de [Murcia](murcia.md), lo que se recibe no es un programa que dibuja la ciudad, sino datos: dónde está cada edificio y cuánto mide, por dónde van las calles, las alturas del terreno y 46 monumentos ya modelados. Un programa propio lee esos datos y escribe la ciudad en el formato de Open City.

## Índice
1. [Resultado y fuentes](#1-resultado-y-fuentes)
2. [Qué se aprovechó y qué se rehízo](#2-qué-se-aprovechó-y-qué-se-rehízo)
3. [Cómo se trajo, paso a paso](#3-cómo-se-trajo-paso-a-paso)
4. [Lo que hubo que añadir al juego](#4-lo-que-hubo-que-añadir-al-juego)
5. [Lo descartado](#5-lo-descartado)
6. [Errores y solución](#6-errores-y-solución)
7. [Para traer otro mapa así](#7-para-traer-otro-mapa-así)
8. [Pendiente y por confirmar](#8-pendiente-y-por-confirmar)

Las órdenes exactas para rehacerla están en [`tools/ciudades/santander/LEEME.md`](../../tools/ciudades/santander/LEEME.md). Aquí se cuenta el porqué.

## 1. Resultado y fuentes

El centro se recorre a tamaño real: 768 × 256 m, del Ayuntamiento a Pancho Cossío, más el muelle del Centro Botín. El resto de la ciudad y la bahía se ven alrededor, con su relieve, pero no se pisan. Se entra en 67 de las 135 casas del centro.

| Fuente | Qué se usa | Condiciones |
| --- | --- | --- |
| vuela-santander-mapas (versión `63bdc05`) | 13.509 edificios, 7.727 tramos de calle, 13.500 árboles, costa, relieve y 46 monumentos | Datos ODbL de OpenStreetMap; relieve y modelos, CC BY 4.0 |
| MDT05 (IGN) | Alturas junto a la Catedral, un punto cada 5 m, y el suelo en las bocas del túnel | CC BY 4.0 |
| MDSnE 2,5 m (IGN) | Alto de las casas, medido con láser | CC BY 4.0 |
| Foto aérea PNOA (IGN) | Medir la glorieta, el Paseo de Pereda, los muros y las rampas del túnel | CC BY 4.0 |
| Notas de la Fundación Botín (21/06/2014) y del Puerto (23/06/2014) | Medidas del túnel de Antonio López | Solo consulta |

**La licencia cambió la norma del proyecto.** Hasta entonces no se admitía OpenStreetMap. El 28/12 se decidió admitirlo en ciudades que se publiquen enteras como `ODbL-1.0` y citen a sus colaboradores. No afecta al código del juego ni a las demás ciudades. El texto que hay que citar está en [`ciudades/santander/LEEME.md`](../../ciudades/santander/LEEME.md).

**De dónde sale este documento:** de git, de las guías del proyecto y de las conversaciones y notas de trabajo del 28/12, hasta que se publicó, junto con Murcia y Palma. Las posteriores a las 10:00 estaban en otro ordenador, en los perfiles `claude` y `claude-angel`. En `claude-corsoft` no hay nada de esta ciudad.

## 2. Qué se aprovechó y qué se rehízo

| Parte | Qué se hizo | Motivo |
| --- | --- | --- |
| Edificios | El programa levanta cada uno con su planta y su altura | El mapa trae medidas, no fachadas |
| Fachadas | Pintadas por un programa propio | El mapa no dice cómo son. No hay fotos ni rótulos copiados |
| Interiores | Inventados, colocados detrás de escaparates que ya existían | El mapa no los trae |
| Monumentos | Se copian tal cual, salvo siete | Son modelos terminados. Se adaptaron los colores de dos, se abrió el paso bajo la torre de la Catedral y se quitaron los rótulos de empresas de cuatro |
| Calles con tráfico | Seguidas a mano sobre el mapa | Los coches necesitan carriles, cruces y semáforos exactos |
| Aceras y calzadas | Las añade el programa a partir de esas calles | Así siempre coinciden con el tráfico |
| Terreno | El real, retocado para poder conducir | El original es demasiado basto para pisarlo |
| Ciudad lejana y bahía | Decorado, sin choques | El juego carga la ciudad entera al arrancar |
| Peatones, tiendas y encargos | Nuevos, escritos a mano | Dependen de cómo funciona Open City |

## 3. Cómo se trajo, paso a paso

```mermaid
flowchart TB
  A["<b>vuela-santander-mapas</b><br/>Edificios, calles, árboles, costa, alturas y monumentos"]
  B["<b>Calles a mano</b><br/>trazado/: solo las que llevan tráfico"]
  C["<b>genera.py</b><br/>Pasa las medidas y hace terreno, casas, choques y fondo"]
  D["<b>ciudades/santander</b><br/>No se edita a mano lo generado"]
  E["<b>A mano</b><br/>city.toml y paseos de la gente"]
  F["<b>Validar y recorrer</b>"]
  A --> C
  B --> C --> D --> F
  E --> D
  F -->|corregir el programa y repetir| C
```

1. **Mirar tamaño y licencia.** Solo los edificios ocupan unos 490 cuadrados de 256 m, y las ciudades de entonces tenían uno o dos. De ahí salió la división entre centro jugable y fondo.
2. **Pasar las medidas.** El mapa viene en longitud y latitud. Se convierte a metros y se desplaza (`x + 848`, `z − 256`). La altura 0 del juego son 4,1 m sobre el mar, la del Paseo de Pereda.
3. **Hacer una primera versión llana.** Sirvió para ver la ciudad pronto, con tráfico, gente y fondo.
4. **Añadir las cuestas.** El suelo pasó a ser una cuadrícula de 2 m sacada del relieve real, con tres retoques: las calles son llanas de acera a acera, las que llevan tráfico suben como mucho un 14 % y cada monumento se apoya a la altura de su modelo.
5. **Tratar aparte la Catedral.** El relieve general tiene un punto cada 21 m y no recoge muros ni escaleras. Allí se usa el de 5 m, y los escalones se ponen en `catedral.py`. La torre del modelo era maciza: se recortó para que la escalinata pase por debajo, como en la realidad.
6. **Unir los cuadrados y hacer el túnel.** Los coches pasan de un distrito a otro y circulan bajo los Jardines de Pereda.
7. **Abrir casas.** `interiores.py` busca escaparates con acera llana delante y sitio detrás. Por fuera solo desaparece la hoja de una puerta que ya estaba pintada, así que la fachada no pierde detalle.
8. **Hacer el fondo ligero.** Casas y árboles lejanos se agrupan, usan materiales sencillos y no dan sombra.
9. **Regenerar y comprobar.** Todo se rehace en alrededor de un minuto y siempre sale igual. Si algo está mal, se corrige el programa, no el resultado.

## 4. Lo que hubo que añadir al juego

El juego daba por hecho que el suelo era plano en unos 20 archivos. Todo esto lo puede usar ya cualquier ciudad, y las llanas siguen igual:

| Novedad | Dónde se escribe |
| --- | --- |
| Suelo con cuestas, que siguen calles, coches, gente, policía y encargos | `relief.toml` |
| Pasos inferiores y túneles | `[[underpass]]` en `city.toml` |
| Calles que unen distritos | `[[link]]` en `city.toml` |
| Glorietas en las que se cede el paso | `roundabout` en el cruce, dentro de `streets/` |
| Líneas de autobús con sus paradas en orden | `[[bus_line]]` en `city.toml` |
| Turnos en los cruces sin semáforo | Nada: los coches lo hacen solos |
| Casas del decorado en las que se entra | `rooms.toml` |
| Mar hasta el horizonte | `[sea]` en `city.toml` |
| Modelos de fondo, que no dan sombra o se ocultan de lejos | `backdrop` y `hide_beyond` |

Cómo se usan está en [CIUDADES.md](../CIUDADES.md). Murcia aprovechó después las cuestas y los enlaces entre distritos.

## 5. Lo descartado

| Descartado | Motivo | En su lugar |
| --- | --- | --- |
| Hacer jugable toda la ciudad | El juego carga todas las calles y edificios al arrancar | Centro jugable y el resto de fondo |
| Dejar el centro llano | La Catedral quedaba al nivel de la calle, y hacia el norte no se parecería a Santander | Cuestas reales |
| Poner cuestas solo en el dibujo | Coches y personas atravesarían el suelo o flotarían | Una sola altura del suelo, que consulta todo el juego |
| Usar el relieve sin retocar | Para conducir hacen falta calles llanas de lado a lado y con un límite de cuesta | Los tres retoques del paso 4 |
| Altitudes del Gobierno de Cantabria, también mirarlas punto por punto | Licencia de uso no comercial. La primera versión tomó de su visor las alturas de la plaza, la escalinata y las rampas del túnel; se cambiaron todas | MDT05 del IGN y, en el túnel, cuentas con las medidas publicadas |
| Vuelo láser del IGN, más fino que el MDT05 | La descarga pide confirmar que no eres un robot, y no se quiso saltar | Para el suelo, el MDT05: el servicio abierto no baja de un punto cada 5 m. Para las casas, el MDSnE, que sale del mismo láser y se baja sin esa pregunta |
| Hacer las casas abiertas con el generador del juego (`parcels/`) | Pone una fachada genérica y obliga a una cuadrícula de 16 m: se perdía el detalle | Dejar la casa como está y meter la tienda detrás de una puerta ya pintada |

## 6. Errores y solución

| Síntoma | Causa | Solución |
| --- | --- | --- |
| La orilla bajaba en rampa hasta el agua | El relieve mezcla la altura del muelle con la del mar | Alargar la altura de la orilla y cortar a plomo |
| Una calle subiría de golpe junto a un monumento | El llano que lo rodea llegaba hasta la calzada | El llano se para en el bordillo |
| Taludes como dunas junto a la Catedral, y Alfonso VIII muy empinada, cuando en realidad es casi llana | El relieve general, con un punto cada 21 m, y el llano que rodeaba el monumento | Relieve de 5 m, muros y escaleras |
| No se podía hacer un escalón en el terreno | El suelo es una superficie continua | Bajarlo por detrás de un muro y taparlo con una losa |
| Un material de césped del juego no servía en un modelo | Tiene dos capas y el modelo solo admite una | Sacar la primera |
| Algunos monumentos sin color | Guardaban los colores en un formato que el juego no lee | Pasarlos a otro, con los mismos colores |
| Muchas casas con un alto que no era el suyo | El mapa lo estima por el número de plantas | Medirlo con el láser del IGN (`alturas.py`): 9.045 de 13.509 casas. Las demás no se veían claras y siguen con la estimación |
| Huecos bajo las casas en cuesta | La casa es plana por debajo y la calle no | Bajar la base hasta el suelo; cada escaparate arranca de su trozo de acera |
| La hilera de árboles del Paseo de Pereda estaba incompleta | Al mapa le faltan árboles | Colocar esos a partir de la foto aérea |
| Choques en un cruce sin semáforo | Nadie cedía el paso | Turnos: pasa quien está más cerca o ya no puede frenar |
| Choques al dar tres carriles al Paseo de Pereda | Los carriles de en medio y de fuera también giraban a la izquierda | En ese cruce solo gira el de dentro |
| La policía entraba en las casas atravesando la fachada | Iba en línea recta hacia el jugador | Llevarla por la puerta y la escalera |
| Un agente acababa encima de la barrera central del túnel | El sitio al azar donde buscaba caía justo ahí | Elegir solo sitios libres |
| Los agentes se hundían 0,15 m en la acera del túnel | La física tenía la acera más alta que la calzada, y `Tunnel::dip` daba siempre la calzada | `dip` da la altura de la acera en su franja; el techo se sigue contando desde la calzada |
| Una patrulla atropellaba al jugador sin frenar y lo dejaba encima del coche | La dotación baja con el coche en marcha. `park` ponía el destino donde estaba; si al frenar cambiaba de carril, dejaba el destino atrás y seguía rodando, sin mirar a nadie | El destino va con el coche hasta que se para |
| Quien huía en el túnel se metía en la barrera central | La huida era una línea recta de 20 m | `ground::flight`: el rumbo libre más parecido, para todo el que huye a pie |
| Con un atasco en el túnel, los agentes no se bajaban y no llegaba nadie | `city::apart` suma 60 m entre dos alturas, y tomaba la rampa y lo cubierto por alturas distintas: a 54 m, la patrulla creía estar a 114 | La rampa y lo cubierto son la misma calzada (`City::share_tunnel`) |
| A quien un coche apartaba estando parado le cambiaba el suelo bajo los pies, y él seguía a la misma altura | `ground::pushed` solo movía en el plano | Lo que sube o baja el suelo, lo sube o baja él. Visto al leer el código, no en el juego |
| Junto al bordillo del túnel, algunas personas bien apoyadas salían a entre −0,07 y −0,15 m | La acera de un tramo era una sola pieza de 117 m, y un rayo contra algo tan alargado es aproximado: daba en ella hasta 12 cm antes del borde | La acera física va en trozos de 1 m (`city_physics::underpass`). Centrar la pieza en su sitio no arregla nada |
| Quien se enfadaba y se paraba recién pisado un bordillo se quedaba a medio subir | `grudge::pursue` solo corregía la altura mientras avanzaba | La corrige también parado, y un bordillo lo sube de una vez. Reproducido en una prueba, no visto en el juego |
| La patrulla que había perseguido al jugador en coche se atascaba y su dotación no se bajaba nunca | Deja de ser tráfico y pasa a ser un coche físico, y el tiempo de espera solo se contaba en el tráfico. Además maniobra sin salir del sitio | `Pursuer::held` cuenta lo que lleva sin salir de 4 m |
| 34–38 imágenes por segundo en el Paseo de Pereda | Otros programas ocupaban el ordenador | Repetir con el equipo libre: 102 de mediana |
| Al quitar el rótulo del banco se estropeaban los balcones | Dos trozos del modelo comparten la lista de índices, y al cambiar uno cambiaba el otro | El trozo que cambia estrena su propia lista (`erase`, en `glb.py`) |
| Los monumentos seguían sin comprimir | `comprime.py` solo miraba `models/`, no sus carpetas | Que recorra también las de dentro |
| Las pruebas cerraron la pantalla de otra sesión | Las dos usaban el mismo nombre | Un nombre propio para cada ciudad |

**Fallos de las propias pruebas.** Conviene mirarlos, porque daban por bueno lo que no lo era, o al revés:

| Síntoma | Causa | Solución |
| --- | --- | --- |
| La prueba de cuestas pasaba sin haber medido al jugador ni una vez | Medía justo en la raya entre dos cuadros del suelo, donde no se detecta nada | Medir unos milímetros al lado, y que «cero medidas» cuente como fallo |
| Algún paseante salía a +0,5 m del suelo encima del túnel, una medida de cada 60.000 | El desvío de unos milímetros también cae a veces en la raya; el rayo no toca el suelo y da en el techo del túnel, medio metro más abajo | Dos rayos, uno a cada lado, y vale el que menos se separa |
| `cuestas` dio 0 fallos al integrar la PR 16 y luego fallaba en 5 de 6 pasadas | Gente, patrullas y huidas cambian en cada pasada: una sola no dice nada | Repetirla, sin más de dos juegos a la vez: con tres se llenó la memoria de la gráfica (8 GB) y uno se cerró |
| La policía no llegaba a las casas lejanas | El juego daba la persecución por terminada a los 27 s | Mantenerla mientras dura la prueba, sin tocar los límites |
| La escalinata de la Catedral daba tres fallos | Dos eran por meter un coche en ella | No probar el coche donde la cuesta pasa del 20 % que se admite en una calle |

Los fallos al unir esta rama con las demás están en [Murcia](murcia.md#6-errores-y-solución).

**Fluidez final** (28/12, 1920 × 1080, RTX 4060): entre 94 y 107 imágenes por segundo en el muelle, el Paseo de Pereda y la plaza del Ayuntamiento. En la calle con más casas abiertas, de 98 a 100. Tras unirla con los coches nuevos, las medianas fueron 105, 100 y 102, casi iguales que antes. La tabla completa está en la guía de la herramienta.

## 7. Para traer otro mapa así

- [ ] Sé qué licencia tiene cada capa: edificios, calles, relieve y modelos.
- [ ] Si hay OpenStreetMap, la ciudad entera va como `ODbL-1.0` y cita a sus colaboradores.
- [ ] He separado qué se pisa y qué solo se ve.
- [ ] Sé a qué altura real corresponde la altura 0 del juego.
- [ ] El programa está en `tools/ciudades/<ciudad>/`, da siempre el mismo resultado y dice qué archivos no se tocan a mano.
- [ ] Las cuestas se han decidido **antes** de colocar edificios: cambiarlas después obliga a apoyarlo todo otra vez.
- [ ] Las calles con tráfico están revisadas a mano.
- [ ] `validate` acaba sin errores, y han pasado `OC_PRUEBA=cuestas` y `OC_PRUEBA=interiores`.

**Qué se puede reutilizar:** `relieve.py` sirve para cualquier ciudad con cuestas, y Murcia ya lo usa. `glb.py` y `texturas.py` valen de base para escribir modelos y pintar fachadas.

**Un mapa de datos o un juego ajeno:** los datos dan una ciudad regular y fácil de rehacer, pero con fachadas inventadas. Un juego ajeno da edificios más parecidos a los reales, a cambio de más trabajo para sacarlos y de depender de cómo esté hecho.

## 8. Pendiente y por confirmar

- No se entra en 68 casas del centro. De las 67 en las que sí, en 65 se sube al primer piso, y en ninguna más arriba.
- Las 66 originales se recorrieron andando sin fallos antes de unir las ramas; con las alturas nuevas se han probado 7 con `OC_PRUEBA=interiores`.
- Las casas no se rompen, y la gente de la calle no entra en ellas.
- Por la calle, la policía a pie atraviesa los edificios; dentro de las casas puede atravesar un mueble.
- La profundidad del túnel, −6,0 m, está calculada: 5,00 m libres más 0,90 m de techo y tierra, que es una estimación. El trazado mide 75 y 83 m de rampas y 222 m cubiertos; las notas dicen 66, 87 y 219.
- La mediana del Paseo de Pereda acaba 30 m antes que la real, y su franja de aparcamiento no tiene coches.
- Ampliar la zona jugable. El juego ya carga por partes las ciudades grandes ([CIUDADES.md](../CIUDADES.md), apartado 9); falta partir los modelos de la ciudad por distritos.
- En la rampa del túnel, un coche del tráfico atropelló al jugador parado en la calzada: 1 vez en unas 150 pasadas de `cuestas`, a unos 7 m/s. No fue una patrulla. Causa sin averiguar.
- **Polígonos:** 45 de los 46 monumentos están dentro del límite de su planta; `palacete_embarcadero_hi.glb` tiene 29.295 triángulos (planta 20,0 × 23,6 m, límite 25.000). Queda pendiente de aligerar o de la revisión de límites.
- **Rótulos:** se han quitado por programa los 4 de marcas reales detectados (`banco_santander_hi`, `pctcan_bisalia`, `estacion_ferrocarril` y `gran_hotel_sardinero`); queda repasar visualmente el resto de monumentos de fondo por si quedara algún rótulo legible.
