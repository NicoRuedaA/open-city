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

El centro se recorre a tamaño real: 768 × 256 m, del Ayuntamiento a Pancho Cossío, más el muelle del Centro Botín. El resto de la ciudad y la bahía se ven alrededor, con su relieve, pero no se pisan. Se entra en 66 de las 135 casas del centro.

| Fuente | Qué se usa | Condiciones |
| --- | --- | --- |
| vuela-santander-mapas (versión `63bdc05`) | 13.509 edificios, 7.727 tramos de calle, 13.500 árboles, costa, relieve y 46 monumentos | Datos ODbL de OpenStreetMap; relieve y modelos, CC BY 4.0 |
| MDT05 (IGN) | Alturas junto a la Catedral, un punto cada 5 m | CC BY 4.0 |
| Foto aérea PNOA (IGN) | Medir la glorieta, el Paseo de Pereda, los muros y las rampas del túnel | CC BY 4.0 |
| Nota de la Fundación Botín (21/06/2014) | Medidas del túnel de Antonio López | Solo consulta |
| Visor de altitudes del Gobierno de Cantabria | Comprobar a ojo alturas puestas a mano | No se copia nada: su licencia no permite uso comercial |

**La licencia cambió la norma del proyecto.** Hasta entonces no se admitía OpenStreetMap. El 28/12 se decidió admitirlo en ciudades que se publiquen enteras como `ODbL-1.0` y citen a sus colaboradores. No afecta al código del juego ni a las demás ciudades. El texto que hay que citar está en [`ciudades/santander/LEEME.md`](../../ciudades/santander/LEEME.md).

**De dónde sale este documento:** de git, de las guías del proyecto y de las conversaciones y notas de trabajo de la mañana del 28/12. No se han encontrado las conversaciones de la tarde; ese tramo sale solo de git y de las guías.

## 2. Qué se aprovechó y qué se rehízo

| Parte | Qué se hizo | Motivo |
| --- | --- | --- |
| Edificios | El programa levanta cada uno con su planta y su altura | El mapa trae medidas, no fachadas |
| Fachadas | Pintadas por un programa propio | El mapa no dice cómo son. No hay fotos ni rótulos copiados |
| Interiores | Inventados, colocados detrás de escaparates que ya existían | El mapa no los trae |
| Monumentos | Se copian tal cual, salvo tres | Son modelos terminados. Se adaptaron los colores de dos y se abrió el paso bajo la torre de la Catedral |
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
5. **Tratar aparte la Catedral.** El relieve general tiene un punto cada 21 m y no recoge muros ni escaleras. Allí se usa el de 5 m, y los escalones se ponen en `catedral.py`.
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
| Descargas de altitud del Gobierno de Cantabria | Licencia de uso no comercial | MDT05 del IGN |

## 6. Errores y solución

| Síntoma | Causa | Solución |
| --- | --- | --- |
| La orilla bajaba en rampa hasta el agua | El relieve mezcla la altura del muelle con la del mar | Alargar la altura de la orilla y cortar a plomo |
| Una calle subiría de golpe junto a un monumento | El llano que lo rodea llegaba hasta la calzada | El llano se para en el bordillo |
| No se podía hacer un escalón en el terreno | El suelo es una superficie continua | Bajarlo por detrás de un muro y taparlo con una losa |
| Un material de césped del juego no servía en un modelo | Tiene dos capas y el modelo solo admite una | Sacar la primera |
| Algunos monumentos sin color | Guardaban los colores en un formato que el juego no lee | Pasarlos a otro, con los mismos colores |
| Huecos bajo las casas en cuesta | La casa es plana por debajo y la calle no | Bajar la base hasta el suelo; cada escaparate arranca de su trozo de acera |
| La hilera de árboles del Paseo de Pereda estaba incompleta | Al mapa le faltan árboles | Colocar esos a partir de la foto aérea |
| 34–38 imágenes por segundo en el Paseo de Pereda | Otros programas ocupaban el ordenador | Repetir con el equipo libre: 102 de mediana |
| Las pruebas cerraron la pantalla de otra sesión | Las dos usaban el mismo nombre | Un nombre propio para cada ciudad |

**Fluidez final** (28/12, 1920 × 1080, RTX 4060): entre 94 y 107 imágenes por segundo en el muelle, el Paseo de Pereda y la plaza del Ayuntamiento. En la calle con más casas abiertas, de 98 a 100. La tabla completa está en la guía de la herramienta.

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

- No se entra en 69 casas del centro, y en las demás solo se sube al primer piso.
- Las casas no se rompen, y la gente de la calle no entra en ellas.
- Por la calle, la policía a pie atraviesa los edificios; dentro de las casas puede atravesar un mueble.
- La profundidad del túnel entre las dos bocas es una estimación.
- Ampliar la zona jugable exige antes que el juego cargue la ciudad por partes.
- **Por confirmar:** qué se hace con los rótulos de marcas reales de algunos monumentos, como el del Banco de Santander. La licencia de los modelos no cubre logotipos, y [CIUDADES.md](../CIUDADES.md) pide no usar marcas.
