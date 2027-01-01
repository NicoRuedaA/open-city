# Haz tu propia ciudad

El juego y las ciudades van por separado, como una consola y sus cartuchos. El juego pone los coches, la gente, la policía, la lluvia y los menús. La ciudad es **una carpeta** dentro de `ciudades/` con textos y modelos, y con ella puedes cambiar calles, casas, tiendas y encargos **sin programar**.

## Índice
1. En cinco pasos
2. Qué hay en la carpeta
3. Cómo se mide
4. `city.toml`: la ficha de la ciudad
5. `streets/`: calles, aceras y carriles
6. `scenery/`: todo lo que se coloca
7. `parcels/` y `districts/`: casas en las que se entra
8. `crowd/`: por dónde pasea la gente
9. Modelos y dibujos propios
10. Probar y encontrar fallos
11. Qué se puede publicar
12. Enviar tu ciudad
13. Lo que todavía no se puede hacer
14. `territorio/`: un municipio entero

## 1. En cinco pasos
Antes hay que tener el proyecto funcionando: [ENTORNO_DESARROLLO.md](ENTORNO_DESARROLLO.md).

1. Copia `ciudades/ejemplo` y ponle otro nombre a la carpeta: minúsculas, sin espacios ni acentos (`ciudades/mi_ciudad`).
2. En `ciudades/mi_ciudad/city.toml` cambia `name`, `description`, `authors` y `provenance`.
3. Ábrela: `OC_CIUDAD=mi_ciudad cargo run --release -p city_app`. También sale en el menú de inicio, en «Elegir localidad».
4. Cambia algo (por ejemplo, mueve un banco en `scenery/d1_0.toml`), cierra el juego y vuelve a abrirlo.
5. Pasa el comprobador: `cargo run -p city_tools -- validate mi_ciudad`. Dice qué está mal y en qué archivo.

Lo más cómodo es ir de poco en poco: un cambio, una prueba.

## 2. Qué hay en la carpeta
| Archivo | Para qué sirve | ¿Obligatorio? |
| :--- | :--- | :--- |
| `city.toml` | Nombre, dónde se empieza, tiendas, encargos | Sí |
| `streets/d1_0.toml` | Calles, aceras y carriles | Solo en distritos `free` |
| `scenery/d1_0.toml` | Árboles, bancos, farolas, edificios de relleno | No |
| `crowd/d1_0.toml` | Paseos de la gente | No |
| `relief.toml` | Cuestas: la altura del suelo (apartado 3) | No. Sin él, todo es llano |
| `rooms.toml` | Casas de tus modelos en las que se entra (apartado 9) | No |
| `districts/d1_0.toml` | Lista de las casas en las que se entra | Si hay `parcels/` |
| `parcels/d1_0_m04_06/` | Una casa en la que se entra | No |
| `models/*.glb` | Modelos 3D propios | No |
| `signs/*.png` | Dibujos de los rótulos | No |
| `materiales/` | Materiales pintados y sus texturas (apartado 9) | No |
| `territorio/` | Un municipio entero alrededor de los distritos (apartado 14) | No |
| `coches.toml` | Qué coches circulan y cuáles usa la policía ([COCHES.md](COCHES.md)) | No |
| `generated/` | La crea el juego. No se toca ni se envía | — |

Son textos `.toml`: se abren con cualquier editor. Lo que va detrás de `#` es una nota para personas. Los archivos de `ciudades/ejemplo` están comentados y son la mejor chuleta.

El `d1_0` del nombre es el **distrito**, un cuadrado de 256 × 256 metros. Hay de dos clases:

| Clase | Qué es | Cuándo conviene |
| :--- | :--- | :--- |
| `grid` | Calles en cuadrícula, que pone el juego. Solo puede haber uno | Para tener barrio sin dibujar nada |
| `free` | Calles que dibujas tú | Para que se parezca a un sitio |

Una ciudad puede tener un solo distrito `free`, o varios. Todas se cargan igual: el juego monta los de alrededor de quien juega y quita los que quedan lejos. No hay que pedirlo, y la ciudad no lo puede cambiar. Lo que conviene saber si es grande está en el apartado 9, «Ciudades grandes».

## 3. Cómo se mide
Todo va en **metros** y como `[x, z]`: `x` crece hacia el este y `z` crece hacia el **sur**. El distrito `[1, 0]` va de x 256 a 512 y de z 0 a 256.

```text
            norte (z baja)
                 │
 oeste (x baja) ─┼─ este (x sube)
                 │
             sur (z sube)
```

- Rectángulo: `[x0, z0, x1, z1]`, de la esquina noroeste a la sureste.
- Alturas: se cuentan desde el suelo de cada sitio. En una ciudad llana la calle está a 0 y la acera, a 0,15.
- Giros (`yaw_deg`): en grados, en sentido contrario a las agujas del reloj visto desde arriba.

### Cuestas: `relief.toml`
Es una cuadrícula con la altura del suelo, en metros, en cada esquina:
```toml
at = [-48.0, -48.0]     # esquina noroeste (x, z)
cell = 2.0              # lado de cada cuadro
heights = [             # una fila por cada z, de norte a sur; dentro, de oeste a este
    [5.8, 5.7, 5.7],
    [5.6, 5.5, 5.4],
]
```
- Tiene que cubrir todos los distritos. Fuera de ella, el suelo sigue a la altura del borde.
- Las calles, las aceras y la gente siguen el suelo solas. Bancos, árboles y edificios se quedan rectos, a la altura de su punto `at`; a los `building` se les pone un zócalo hasta el suelo más bajo.
- **Por las calles, como mucho un 20 % de cuesta** (2 m de subida en 10 m). `validate` dice dónde te pasas.
- Las casas en las que se entra (`parcels/`) se apoyan a la altura del suelo de su puerta. Son planas por debajo: bajo toda la parcela, el suelo puede variar 0,15 m como mucho. Si no, `validate` lo dice.

Con números a mano solo salen cuestas sencillas. Para un sitio real, mejor un guion: el de Santander es `tools/ciudades/santander/relieve.py`, y Murcia lo usa también (`tools/ciudades/murcia/suelo.py`).

## 4. `city.toml`: la ficha de la ciudad
```toml
format = 1                              # no se cambia
name = "Mi ciudad"
description = "Lo que se lee en el menú."
authors = ["Tu nombre o apodo"]
license = "CC0-1.0"                     # o "CC-BY-4.0", o "ODbL-1.0" (apartado 11)
provenance = "De dónde sale: inventada, fotos propias…"

[start]                                 # dónde se aparece y hacia dónde se mira
at = [350.0, 222.0]
look_at = [350.0, 190.0]

[[district]]                            # uno por distrito
at = [1, 0]
kind = "free"
cars = 16                               # coches que circulan
```

Lo demás es opcional. Si no lo pones, esa parte no existe en tu ciudad:

| Apartado | Qué pone | Campos |
| :--- | :--- | :--- |
| `[car]` | Coche aparcado para empezar | `at`, `towards` (hacia dónde apunta el morro) |
| `[shops]` | Taller (se entra en coche) y armería (a pie) | `garage`, `guns` |
| `[[store]]` | Puesto con dependiente, que se puede atracar | `name`, `at` (el mostrador), `towards` (hacia dónde mira el dependiente). Deja 2 m libres delante y uno detrás. Con `press = true` es un quiosco, donde se leen los periódicos de `prensa/` ([guía](../prensa/LEEME.md)) |
| `[police]` | De qué cuerpo es la policía. Sin ello, la de siempre | `patrol` (quien pasea y quien acude primero) y `backup` (quien llega con cuatro estrellas o más; sin él, los mismos). Son nombres de uniforme (más abajo) |
| `[jobs]` | Encargos de reparto y de aguantar a la policía | `delivery`, `survive` |
| `[jobs.race]` | Contrarreloj | `at`, `lap` (aros en orden, en el mismo distrito que la salida) |
| `[show]` | Combate de baile con público | `at`, `open` (dirección por la que se llega) |
| `[skyline]` | Casas y montes a lo lejos | `built` (donde no van), `reach` (hasta dónde), `center`, `hills`, `avenue` |
| `[map]` | Dibujo propio del minimapa | `image`, `area`. Sin esto, el juego lo pinta solo |
| `[[place]]` | Dibujo sobre el minimapa | `icon` (`monumento` o `estacion`, de `assets/ui/`), `at` |
| `[[door]]` | Puerta que se cruza con la E, de la calle a una sala y vuelta | `name` («la Catedral»), `outside` e `inside`: `{ at = [x, altura, z], towards = [x, z] }`, con la altura contada desde el suelo de ahí. La sala puede estar en alto, donde no se vea |
| `[train]` | Tren que va y viene en línea recta | `from`, `to`, `stops = [{ at_m = 40.0, wait_s = 10.0 }]` |
| `[[link]]` | Une una calle con la de otro distrito (más abajo) | `from`, `to`: cada uno, `{ district = [0, 0], node = "…" }` |
| `[[bus_line]]` | Línea de autobús, ida y vuelta | `name`, `buses` (cuántos van a la vez), `stops` (nombres de parada, en orden; de la última se vuelve a la primera) |
| `[[underpass]]` | Paso inferior: una calle que va por debajo del suelo (más abajo) | `name`, `axis`, `half_width`, `covered`, `clearance` (`walkway`, `barrier`) |
| `[[bridge]]` | Puente por el que se circula, sobre un río u otra calle (más abajo) | `name`, `axis`, `half_width` (`walkway`, `open`, `thickness`, `piers`, `parapet`, `finish`, `railing`, `hidden`) |
| `[sea]` | Mar alrededor, hasta el horizonte. No se pone con `[skyline]`: el fondo lo dibujas tú | `level`: altura del agua, bajo cero (`-3.6`) |
| `[[furnished]]` | Muebles en el bajo de una casa | `parcel`, `room` (`kitchen_and_bath` o `living_room`), `center`, `yaw_deg`, `rect` |

Sin `[sea]`, el juego pone alrededor una llanura hasta el horizonte. Si todos los distritos llevan `hidden = true` (apartado 5), no: el suelo de lejos también lo traen tus modelos.

### La policía de la ciudad: `[police]`
```toml
[police]
patrol = "guardia-civil"
backup = "uip"
```
- Vale cualquier nombre que tenga un policía en `uniform`, en `assets/npcs/manifiesto.json`. Hoy hay `policia-local`, `guardia-civil`, `uip` y `geo`.
- Si nadie lleva el que pides, salen los de siempre, y `cargo run -p city_tools -- validate <ciudad>` te avisa.
- Quien esté en reserva se carga al salir, y suma 6,6 MB de memoria de la tarjeta gráfica por persona.

### Calles que siguen en otro distrito: `[[link]]`
Sin esto, los coches dan la vuelta al llegar al final de su distrito.
```toml
[[link]]
from = { district = [0, 0], node = "mayor-este" }
to = { district = [1, 0], node = "mayor-oeste" }
```
- Cada nudo tiene que ser el final de una sola calle. Las dos llevan los mismos carriles, y entre los nudos puede haber hasta 40 m: ese trozo lo recorren los coches solos.
- La acera y el asfalto de ese trozo los pones tú, como en el resto.
- Entre calles de un sentido, una tiene que llegar al enlace y la otra, salir de él.
- Solo vale entre distritos `free`.

### Pasos inferiores: `[[underpass]]`
```toml
[[underpass]]
name = "Túnel de la Estación"
axis = [[100.0, 80.0, 0.0], [160.0, 80.0, -6.4], [240.0, 80.0, -6.4], [300.0, 80.0, 0.0]]   # x, z y altura de la calzada
covered = [1, 2]        # con techo del punto 1 al 2 (se cuenta desde 0); lo demás son rampas
half_width = 6.0        # del centro a cada muro
clearance = 5.0         # de la calzada al techo; como poco, 3,6
walkway = 1.2           # acera al pie de cada muro
barrier = true          # muro bajo entre los dos sentidos
```
- El juego hace la calzada, los muros, el techo y las luces, y abre el suelo en las rampas. Por encima se anda y se conduce como siempre.
- Para que pasen coches, dibuja una calle en `streets/` con los mismos puntos y `below = true`.
- La ciudad necesita `relief.toml`, aunque sea llana. Las rampas acaban a la altura del suelo y suben como mucho un 20 %.
- Entre el techo y el suelo de encima tienen que quedar 0,3 m.

### Puentes: `[[bridge]]`
```toml
[[bridge]]
name = "Paso elevado"
axis = [[14.0, 192.0, 0.0], [40.0, 192.0, 4.7], [148.0, 192.0, 4.7], [174.0, 192.0, 0.0]]   # x, z y altura de la calzada
half_width = 6.0        # del centro a cada barandilla
walkway = 2.0           # acera a cada lado; sin ella, todo es calzada
open = [1, 2]           # se pasa por debajo del punto 1 al 2 (se cuenta desde 0); lo demás son rampas macizas
piers = [34.0, 58.0]    # pilas, a tantos metros del principio
```
- El juego hace el tablero, la calzada, las aceras, las barandillas y las pilas. La calle de encima se dibuja en `streets/` como cualquier otra: si entra por un extremo del puente, va por arriba.
- **La calle que lo cruza de lado pasa por debajo**, sin tener que decir nada (`below` es solo para `[[underpass]]`). Hacen falta 3,6 m libres para los coches y 2,2 para la gente. Los paseos de `crowd/` van igual: por los extremos, arriba; de lado, abajo.
- El puente empieza y acaba a la altura del suelo, en toda su anchura (como mucho, 8 cm de diferencia). Las cuestas, hasta el 20 %.
- **De orilla a orilla**, deja fuera `open` y mete cada extremo medio metro o más en su orilla. **Sobre una calle**, pon rampas y `open`.
- Una curva o un lomo suave se hacen con varios puntos seguidos.
- Los carriles pasan a 1,1 m o más de la acera, de la barandilla y de las pilas.
- Bancos, farolas y edificios colocados donde hay puente van **encima**, y en su calzada no se ponen. Para algo de debajo, un `model` con `absolute = true`. Los `strip`, `paving` y `floor` se quedan siempre abajo: el pretil de una orilla sigue bajo el puente.
- En cada sitio caben dos alturas: ni un puente sobre otro ni sobre un paso inferior.

| Campo opcional | Qué hace | Si no se pone |
| :--- | :--- | :--- |
| `thickness` | Grueso del tablero | 0,8 m |
| `parapet` | Alto de la barandilla; como poco, 0,9 | 1 m |
| `finish` | Material de tablero, rampas y pilas (los de `scenery/`) | `stone` |
| `railing` | Barandilla de barrotes de ese material, por ejemplo `"iron"` | Pretil macizo |
| `hidden` | El juego pone solo el tablero que se pisa. El aspecto y las cajas (`solid`) de la barandilla los trae un `model`: sin ellas, la gente se cae | El juego lo dibuja y lo cierra |

Los arcos, las torres o los cables de un puente concreto se hacen con un `model` sin `solid`: lo que se pisa y con lo que se choca sigue siendo el `[[bridge]]`. Si el modelo trae el puente entero, con sus pretiles y apartaderos, usa `hidden = true`. Los policías a pie cruzan un `[[hollow]]` por el puente que menos rodeo dé. Hay una ciudad pequeña para probar en `tools/ciudades/prueba_puentes`:
`OC_CIUDADES=tools/ciudades OC_CIUDAD=prueba_puentes cargo run --release -p city_app`.

## 5. `streets/`: calles, aceras y carriles
Se dibuja como un mapa de metro: primero los puntos y luego las líneas que los unen.

**1. Nudos.** Cruces y finales de calle. `lights = true` pone semáforo.
```toml
[[node]]
id = "mayor-centro"
at = [400.0, 136.0]
lights = true
```

**2. Calles.** Pasan por varios nudos y son de dos sentidos, si no dicen otra cosa. Los carriles y los coches salen de aquí.
```toml
[[street]]
name = "Mayor"
through = ["mayor-poniente", "mayor-centro", "mayor-fin"]
stop_before = [13.0, 13.0, 0.0]   # metros antes de cada nudo donde paran los coches; uno por nudo
lanes = [2.5]                     # del centro a cada carril; [2.0, 5.2] son dos por sentido
speed = 9.0                       # metros por segundo: 9 son unos 32 km/h
```
Entre nudo y nudo tienen que quedar al menos 8 m de carril, descontando `stop_before`.

Desde cada carril se tiene que poder llegar a todos los demás. Con dos carriles por sentido en todas las calles no se puede: hace falta alguna de uno que las cruce.

En un cruce sin `lights` pasa primero quien está más cerca de su línea, y nadie entra si no cabe a la salida.

Con varios carriles por sentido, a la izquierda gira el de dentro y a la derecha, el de fuera; los de en medio siguen recto. Donde la calle acaba, el de fuera también puede girar a la izquierda. Entre carril y carril se pinta una raya discontinua, menos en los pasos inferiores.

**Calles de un sentido.** Con `one_way = true` los coches solo van en el orden de `through`:
```toml
[[street]]
name = "Bajada"
through = ["plaza", "mercado", "puente"]
stop_before = [9.0, 9.0, 9.0]
one_way = true
lanes = [-1.7, 1.7]     # de izquierda a derecha: 0 es el centro de la calle, y lo negativo queda a su izquierda
speed = 9.0
```
- Con un solo carril, `lanes = [0.0]`. Entre carril y carril, 2,6 m como poco; mejor 3,3, para que una patrulla pueda adelantar a quien se aparta.
- Donde acaba tiene que seguir otra calle: de una de un sentido no se da la vuelta. Un fondo de saco tiene que ser de dos sentidos.
- **Ojo con las esquinas del barrio:** si en un cruce solo empiezan calles, a ellas no llega nadie; si solo acaban, nadie sale. Alternando los sentidos, el borde tiene que quedar en redondo.
- También sirve para una avenida de dos calzadas en cualquier dirección: dos calles de un sentido, con una manzana estrecha entre ellas como mediana. En una glorieta, cada calzada entra con su nudo `arm_of`.

**Distintos carriles en cada sentido.** `lanes` son los que van en el orden de `through` y `lanes_back`, los contrarios, contados hacia su propia derecha:
```toml
lanes = [0.2, 3.6]      # dos hacia delante
lanes_back = [3.6]      # y uno de vuelta
```
El primer número de `lanes` y el de `lanes_back` tienen que sumar 2,6 o más, para que no choquen de frente.

En los cruces en los que hay alguna de estas calles:
- A la izquierda gira el carril de la izquierda y a la derecha, el de la derecha, y entran en cualquier carril de la otra calle. Si no se puede seguir de frente, giran todos los que quepan.
- Si la calle pasa de tener más carriles a menos, los que sobran se juntan. Si es al revés, se abren.
- Los carriles de en medio pueden cambiar al de al lado al cruzar. En un nudo por el que solo pasa esa calle pueden cambiar todos. Hacen falta 12 m de cruce: `stop_before = 6.0` a cada lado.
- Sin `lights` pasa primero quien llegó antes a la línea.

El juego pinta las rayas y las flechas: al principio de cada tramo, hacia dónde se va, y al final, los giros que se pueden hacer. Entre los dos sentidos la raya es continua si en alguno hay más de un carril.

Para casos menos corrientes:

| Campo | Dónde | Qué hace |
| :--- | :--- | :--- |
| `roundabout = 16.0` | Nudo | Glorieta: el radio por el que se da la vuelta. Quien llega cede el paso. `stop_before` tiene que dejar los carriles fuera del anillo |
| `arm_of = "glorieta"` | Nudo | Final de calle que entra en la glorieta de otro nudo sin apuntar a su centro |
| `turn_back = true` | Nudo con semáforo al final de una avenida | Dan la vuelta todos los carriles, y no solo el de dentro. El de fuera, además, no gira a la izquierda |
| `below = true` | Calle | Va por un `[[underpass]]` |
| `room = [[0.8, 4.2]]` | Calle | Metros libres a la izquierda y a la derecha de cada carril, para rodear algo parado. En una calle de un sentido con un carril hay 0,8 m por lado, y un coche atravesado la corta: si es más ancha, ponlo |
| `room_back` | Calle | Lo mismo para los carriles de `lanes_back` |

**3. Manzanas.** Son las aceras: **lo que no es manzana es calzada**. Cada esquina es `[x, z, a, b]`; `a` y `b` son los metros que se redondean a cada lado (0, esquina en punta).
```toml
[[block]]
name = "Plaza"
corners = [[269.0, 141.0, 4.0, 4.0], [395.0, 141.0, 4.0, 4.0], [395.0, 256.0, 0.0, 0.0], [269.0, 256.0, 0.0, 0.0]]
```

**4. Detalles, opcionales.**

| Apartado | Qué pone |
| :--- | :--- |
| `ground` | Hasta dónde llega el asfalto: lista de contornos `[[x, z], …]`. Sin esto llena el distrito entero; hace falta si dentro hay mar |
| `node = []` y `street = []` | Arriba del todo, si el distrito no tiene tráfico (campo, un parque, un barrio peatonal). En `city.toml`, `cars = 0`. La policía y los taxis que hagan falta ahí salen de la red del distrito con calles más cercano |
| `hidden = true` | Arriba del todo, antes de los nudos: el juego no dibuja calzada, aceras ni rayas, porque el suelo lo trae un modelo tuyo. Los coches y la gente van igual. |
| `crossings` | Pasos de peatones: lista de rectángulos |
| `[[bus_stop]]` | Parada: `street`, `section` (tramo, el primero es 0), `backwards` (sentido contrario), `at` y `name`, para usarla en una `[[bus_line]]`. Ponla en el bordillo de su lado y algo antes del cruce. Sin ninguna `[[bus_line]]`, un autobús las recorre todas |
| `taxi` | Cerca de dónde sale el taxi |
| `center_lines` | Rayas del centro. Sin esto se pintan solas |
| `[avenue]` | Avenida ancha con mediana, de oeste a este |
| `[wear]` | Remiendos y manchas de la calzada. Sin esto se reparten solos |

Los campos de `[avenue]` y `[wear]` están explicados uno a uno en `crates/city_proto/src/city.rs`.

## 6. `scenery/`: todo lo que se coloca
Las piezas van en grupos. El nombre del grupo solo sirve para entenderse. Se apoyan en el terreno; si el suelo lo pone un modelo (una terraza, una placeta con escalones), el grupo lleva `floor`, la altura de ese suelo sobre el cero de la ciudad.
```toml
[[group]]
name = "Plaza"
pieces = [
    { kind = "bench", at = [340.0, 178.0] },
    { kind = "ficus", at = [322.0, 164.0], variant = 1 },
]
```

**Plantas**

| `kind` | Qué es | Campos (entre paréntesis, los opcionales) |
| :--- | :--- | :--- |
| `ficus` | Árbol grande | `at` (`variant`, `scale`) |
| `palm`, `plane_tree` | Palmera, plátano de sombra | `at`, `height` (la palmera, `crown`: cuánto más ancha es la copa) |
| `bush` | Mata suelta | `at` (`variant`, `yaw_deg`) |
| `hedge` | Seto recto | `from`, `to`, `width`, `height`, `species` (`green`, `dark`, `silver`, `lime`) |
| `planter` | Macetero | `at` (`yaw_deg`, `flower`) |
| `park` | Césped con caminos | `ground`, `lawns` (`paths`, `path_width`, `promenade`, `no_grass`, `bald`, `dry`) |

**Mobiliario**

| `kind` | Qué es | Campos |
| :--- | :--- | :--- |
| `bench`, `cabin`, `bus_shelter` | Banco, caseta, marquesina de autobús | `at` (`yaw_deg`) |
| `terrace` | Mesa con sillas | `at` (`yaw_deg`, `umbrella`) |
| `lamp`, `mast_lamp` | Farola de plaza y de calle | `at` |
| `bin`, `bollard`, `clock`, `kiosk`, `playground` | Papelera, bolardo, reloj, quiosco, columpios | `at` |

**Suelos y bloques.** `finish` es el material: `pavement`, `tile`, `dark_tile`, `slate`, `red_tile`, `asphalt`, `stone`, `sandstone`, `wood`, `iron`, `white` o `soil`.

| `kind` | Qué es | Campos |
| :--- | :--- | :--- |
| `floor` | Suelo rectangular | `area`, `top`, `thickness`, `finish` |
| `paving` | Suelo con la forma que quieras | `corners`, `top`, `thickness`, `finish` |
| `strip` | Franja recta. Si mide más de 0,3 m de alto (un pretil, el tablero de un puente), para a la gente y a los coches. Un puente por el que se circula es un `[[bridge]]` (apartado 4) | `from`, `to`, `width`, `y`, `height`, `finish` |
| `block` | Bloque macizo | `center` y `size` (`[x, altura, z]`), `finish` |

**Agua, banderas y luces**

| `kind` | Qué es | Campos |
| :--- | :--- | :--- |
| `water` | Lámina de agua | `corners`, `y`, `look` (`river`, `fountain` o `pool`; la de las fuentes se ilumina de noche y la de una piscina no) y, si es un río y se quiere otro tono, `color` (tres números de 0 a 1, lineales) |
| `jets` | Chorros de una fuente | `streams`: cada uno, `[x, altura, z, vx, vy, vz, altura final, ancho, lo que se abre]` |
| `flag` | Bandera que ondea | `at` e `y` (donde se ata arriba), `size`, `stripes = [[[r, g, b], parte], …]` de arriba abajo; las partes suman 1 (`yaw_deg`) |
| `light` | Luz que se enciende de noche | `at`, `y`, `lumens`, `range` (`towards` la hace foco, con `angle_deg`; `color`; `always` si no se apaga nunca) |

**Edificios en los que no se entra**

| `kind` | Qué es | Campos |
| :--- | :--- | :--- |
| `building` | Edificio de relleno | `at`, `size`, `height`, `style`, `tone` (`tiled`, `variant`, `detailed`, `party_walls`, `split`) |
| `pavilion` | Pabellón con tienda | `at`, `shop` (`cafe`, `bakery`, `bookshop`) |
| `curved_building`, `glass_tower` | Edificio de esquina redonda, torre de cristal | `at` |
| `station`, `fan_canopy` | Estación de tren, marquesina en abanico | `at` (`sign`) |
| `rail_track` | Vía de norte a sur | `from`, `to` |
| `roof_sign` | Rótulo en una cornisa | `at`, `y`, `width`, `sign` |
| `monument` | Monumento con estanque | `at` (`garden`, `lettering`) |

En `building`:
- `style`: `palma` (miradores), `balcones`, `moderna` o `pueblo` (portal, cochera y ventanas; sin tiendas). `tone`: `sillar`, `crema`, `ocre`, `rosa`, `blanco`, `mamposteria` o `mamposteria_gris` (piedra sin labrar, con las esquinas de sillar).
- `detailed`: lados que se ven de cerca (`north`, `south`, `east`, `west`). Pon solo los que dan a la calle: cada uno le cuesta trabajo al ordenador.
- `party_walls`: lados pegados a otra casa, sin ventanas.

**Un río o un foso** se escribe fuera de los grupos: `[[hollow]]` abre un hueco en el suelo, con `corners`, `floor` (la altura del fondo, en negativo) y `wall` (el material de las paredes). El agua se pone aparte, con `water`. Deja siempre una salida, o cierra las orillas: quien caiga tiene que poder volver. En una ciudad con cuestas, `floor` y el `y` de un agua `look = "river"` cuentan desde la altura 0 de la ciudad, como el mar: el río no sube y baja con las orillas. Las paredes sí llegan hasta la calle. El agua de una fuente o de una piscina cuenta desde su suelo.

Fuera de los grupos, `puddles` son los charcos de cuando llueve y `[grime]`, cuántas manchas hay en las aceras.

## 7. `parcels/` y `districts/`: casas en las que se entra
El juego construye el interior solo: tú das la planta y los pisos. Cada casa es una carpeta con un `manifest.toml`; la más sencilla de copiar es `ciudades/ejemplo/parcels/d1_0_m04_06`.

**Dónde va.** El distrito se divide en cuadros de 16 m. `d1_0_m04_06` es el cuadro 4 hacia el este y el 6 hacia el sur, contando desde 0. Su esquina está en x = 256 + 4 × 16 = 320 y z = 6 × 16 = 96. El nombre de la carpeta tiene que coincidir con `district` y `module`.

```toml
district = [1, 0]
module = [4, 6]
size = "32x32"          # 16x16, 32x32 o 64x64
facing = "South"        # lado de la entrada: North, South, East o West
authors = ["Tu nombre"]
license = "CC0-1.0"
provenance = "Planta inventada"

[source]
kind = "imported"
seed = 22               # cámbialo y cambia la casa
generator_version = 19  # no se cambia
place = "Calle Mayor"
origin_lon_lat = [0.0, 0.0]
rotation_deg = 0.0

[[source.buildings]]
reference = "mi_casa"
floors = 3
use = "1_residential"
year = 1960
polygon = [[-15.8, -2.0], [15.8, -2.0], [15.8, -15.0], [-15.8, -15.0]]
facade = { style = "balcones", tone = "rosa", edges = [2] }
```

- `polygon` se mide desde el **centro** de la parcela y con la entrada hacia **−z**. Después `facing` gira la casa entera, así que no hay que girarla a mano.
- `edges` son los lados con fachada bonita, contando desde 0: el 2 va del tercer punto al cuarto.
- En un distrito `free`, la casa no puede pisar la calzada, pero no hace falta que dé a una: puede estar en una calle peatonal.

**Apúntala** en `districts/d1_0.toml`. Sin esto, el comprobador se queja:
```toml
[[parcel]]
module = [4, 6]
size = "32x32"
status = "merged"
holder = "Tu nombre"
```
`heights` se deja a 0. La altura de la casa sale de `relief.toml` (apartado 3).

Las casas de un distrito `grid` usan `kind = "procedural"` y se colocan igual. También puedes modelar una casa entera en Blender: [04_PIPELINE_ARTE_Y_PARCELAS.md](04_PIPELINE_ARTE_Y_PARCELAS.md).

## 8. `crowd/`: por dónde pasea la gente
Cada paseo es cerrado: del último punto se vuelve al primero. Llévalos por la acera y cruza solo por los pasos de peatones.
```toml
[[route]]
name = "Vuelta a la manzana"
walkers = 7
points = [[271.0, 15.0], [393.0, 15.0], [393.0, 129.0], [271.0, 129.0]]

[[route.pause]]        # se paran un rato en el punto 2 (se cuenta desde 0)
point = 2
seconds = 6.0
facing_deg = 180.0     # hacia dónde miran: 0 sur, 90 este, 180 norte

[[route.walker]]       # alguien concreto, a mitad del recorrido
at = 0.5
police = true
```
En vez de `points` puede ir un óvalo: `ring = { center = [350.0, 190.0], radii = [17.0, 9.0] }`.

## 9. Modelos y dibujos propios
- **Modelos**: archivos `.glb` en `models/`, en metros, con el pie en el origen. En Blender: *Archivo → Exportar → glTF 2.0*, formato *glTF binario*. Se colocan en `scenery/`:
  ```toml
  { kind = "model", file = "arco.glb", at = [350.0, 190.0], yaw_deg = 90.0, solid = [{ center = [0.0, 2.6, 0.0], size = [1.0, 4.8, 1.0] }] }
  ```
  `solid` son las cajas con las que se choca, medidas desde el pie. Sin ellas, coches y personas lo atraviesan. Con `bob = 0.03` el modelo flota y se mece esos metros. Un material cuyo nombre acaba en `@noche` se enciende al anochecer. Cada caja admite `yaw_deg` para girarla y `tilt_deg` para inclinarla: lo que sube hacia su `x`. Una escalera es una sola caja inclinada.

  Para lo que solo se ve de lejos hay dos ajustes más: `hide_beyond = 1500.0` esconde cada trozo del modelo a partir de esos metros, y `backdrop = true` dice que es fondo y no da sombra.

  En una ciudad con cuestas, `y` cuenta desde el suelo de `at`. Con `absolute = true` cuenta desde la altura 0 de la ciudad: sirve para modelos grandes que ya traen sus cuestas.
- **Piezas que solo se ven de cerca**: el nombre del nodo del `.glb` dice qué tamaño tienen, `balcón@pequeno`, y el juego decide hasta dónde se ven ([`data/detalle.toml`](../data/LEEME.md)). Los tamaños son `@menudo` (molduras, macetas), `@pequeno` (balcones, rejas), `@mediano` y `@grande`. Los nombres con metros, `@150m`, son de antes: no los uses en modelos nuevos.
- **Árboles con varias versiones**: un nodo por versión, `arbol#rrggbbaa@completo` y `arbol#rrggbbaa@ligero`, con su tono. Si no hay nada más para verlo de lejos, la segunda se llama `@lejos`.
- **Materiales pintados**: en vez de una textura por fachada, un programa del juego pinta el revoco, las ventanas y sus luces. Los programas son del motor ([`assets/materials/pintados`](../assets/materials/pintados/LEEME.md)); la ciudad pone en `materiales/materiales.toml` con cuál se pinta cada material de sus modelos, con qué texturas y con qué números. El ejemplo es `ciudades/burgo_de_osma`.
- **Modelos comprimidos**: un `.glb` puede ir comprimido con zstd, con el mismo nombre, y ocupa la quinta parte. Lo hace `tools/ciudades/comprime.py`.
- **Rótulos**: `.png` en `signs/`, y su nombre en el campo `sign` de la pieza. Si se llama como uno del juego (`rotulo_2.png`), lo sustituye en toda la ciudad, también en las tiendas de las casas.
- **Minimapa**: un `.png` con el norte arriba, en `[map]`.

El arco de la ciudad de ejemplo sale de un guion de Blender, `tools/ciudades/arco.py`.

### Ciudades grandes
- **Un modelo por distrito**, como poco. Cada pieza se monta y se quita con el distrito de su fichero de `scenery/`: un modelo con media ciudad se quedaría en memoria entero.
- **Lo que se ve de lejos.** Un distrito sin montar se ve como suelo y volúmenes lisos, sacados de sus piezas y de las cajas de `solid` de más de 2,5 m. Si quieres algo mejor, pon en su `scenery/` un modelo sencillo del distrito entero con `stand_in = true`: solo se ve mientras el de verdad no está.
- `backdrop = true` es fondo y está siempre: úsalo para montes y barrios a los que no se llega.
- **La gente, los semáforos y el tráfico** van alrededor de quien juega. Las calles, las alturas y las rutas se conocen siempre, así que el GPS y los autobuses cruzan toda la ciudad.
- **A qué distancia** se monta cada cosa lo decide el juego, no la ciudad: está en [`data/carga.toml`](../data/LEEME.md).
- **Para probarla:** copia `data/`, baja las distancias de `carga.toml` en la copia y arranca con `OC_DATA=<la copia>`: los fallos del borde salen enseguida.

### Casas de tus modelos en las que se entra: `rooms.toml`
Si la casa y sus muebles son modelos tuyos, el juego necesita saber dónde está la planta y por dónde se pasa:
```toml
[[room]]
name = "Librería"
corners = [[300.0, 80.0], [310.0, 80.0], [310.0, 88.0], [300.0, 88.0]]   # la planta, en orden
floors = [0.0, 4.1]                       # altura de cada piso
door = [[307.0, 79.0], [307.0, 81.0]]     # un punto de la calle y otro de dentro
stairs = { aisle = [301.0, 85.0], foot = [302.0, 87.4], top = [308.0, 87.4], landing = [309.0, 86.0], half_width = 0.5 }
```
- Bajo la planta el juego quita la acera y el terreno: el suelo, las paredes, la escalera y el techo los pone tu modelo, con sus cajas `solid`. Con caja en el techo, dentro no llueve.
- `stairs` es opcional y une los dos primeros pisos. `aisle` y `landing` son por dónde se llega al pie y por dónde se sale arriba, a un lado de la escalera.
- La policía usa estos puntos: entra por la puerta y sube. Desde la calle solo ve a quien está dentro si no hay pared en medio.
- El juego pone una luz en cada piso, encendida cuando estás cerca.
- La ciudad necesita `relief.toml`, aunque sea llana.
- El comprobador recorre el camino de la calle al último piso y avisa si una caja no deja pasar.

En la partida se comprueba con `OC_PRUEBA=interiores` ([ENTORNO_DESARROLLO.md](ENTORNO_DESARROLLO.md)). El ejemplo que funciona es `ciudades/santander`.

## 10. Probar y encontrar fallos
| Quiero… | Orden |
| :--- | :--- |
| Abrir mi ciudad | `OC_CIUDAD=mi_ciudad cargo run --release -p city_app` |
| Comprobarla | `cargo run -p city_tools -- validate mi_ciudad` |
| Ver también lo que está bien | la misma, con `--all` |
| Empezar en otro sitio | `OC_START="330,150"` delante de la orden de abrir |
| Tener mis ciudades en otra carpeta | `OC_CIUDADES=/ruta/a/mis/ciudades` |

En Windows (PowerShell) la variable va aparte: `$env:OC_CIUDAD="mi_ciudad"; cargo run --release -p city_app`.

Si tu ciudad no se puede abrir, el juego dice por qué en la consola y abre otra. Los fallos más normales:

| Aviso | Qué pasa |
| :--- | :--- |
| `unknown field` | Una palabra mal escrita. Dice la línea |
| «pasa por el nudo «x», que no existe» | El nombre de `through` no coincide con ningún `[[node]]` |
| «lleva un número por nudo» | Faltan o sobran números en `stop_before` |
| «la casa … se mete en …» | La planta pisa la calzada u otra cosa. Muévela o encógela |
| «tiene una cuesta del…» | La calle sube más de un 20 %. Suaviza `relief.toml` en ese sitio |
| «está en cuesta» | El suelo sube bajo una casa de `parcels/`. Aplana `relief.toml` en su parcela |
| «un `link` no encaja» | Uno de sus nudos no existe, o no es el final de una sola calle |
| «no se puede volver al resto de la ciudad» | De esas calles no se sale, casi siempre porque una de un sentido acaba en nada. Dale la vuelta a alguna o hazla de dos |
| «ahí no se puede llegar desde el resto de la ciudad» | Lo contrario: de ese nudo solo salen calles |
| «sus sentidos van uno contra otro» | Un `link` une dos calles de un sentido que llegan las dos a él, o que salen las dos |
| «los dos sentidos se pisan» | `lanes` y `lanes_back` empiezan demasiado cerca del centro |
| «pasa por paradas que no existen o que no están unidas por calles» | Un nombre de `stops` no está en ningún `[[bus_stop]]`, o falta un `[[link]]` entre dos distritos |
| «el techo asoma del suelo» | El paso inferior va poco hondo en ese punto. Baja `axis` o acorta `covered` |
| «el puente «x»: … queda un escalón» | El primer o el último punto de `axis` no está a la altura del suelo, o el suelo está ladeado ahí. Iguala uno a otro |
| «el suelo asoma … por encima de la calzada» | `relief.toml` sube más que el puente en ese punto. Sube `axis` o mueve el extremo |
| «un carril cae en un hueco del suelo» | La calle cruza un `[[hollow]]` sin puente |
| «un carril choca con la rampa del puente» | La calle de debajo pasa por la parte maciza. Alarga `open` o apártala |
| «bajo el puente «x» quedan…» | No cabe quien pasa por debajo. Sube el puente o haz más fino el tablero |
| «no se cabe en…» | En una casa de `rooms.toml`, una caja `solid` corta el paso entre la calle y el último piso. Muévela, o cambia `aisle` y `landing` |
| «está dentro de un edificio» | El comienzo o una tienda ha quedado dentro de una pared |

Cada ciudad tiene sus propias partidas guardadas: no se mezclan.

## 11. Qué se puede publicar
- **Licencia**: `CC0-1.0` (que cualquiera lo use), `CC-BY-4.0` (igual, pero citándote) u `ODbL-1.0` (la de OpenStreetMap). No se admiten otras.
- **Todo tiene que ser tuyo o poder compartirse.** En `provenance` se dice de dónde sale.
- **Nada de otros juegos**, ni marcas o logotipos reales.
- **OpenStreetMap se puede usar** si la ciudad entera va con `license = "ODbL-1.0"` y `provenance` dice «© colaboradores de OpenStreetMap (ODbL)». Quien cambie esos datos y los publique tiene que compartirlos igual. No se pueden pasar a `CC0-1.0` ni a `CC-BY-4.0`. Ejemplo: `ciudades/santander`. En España también sirve el Catastro, citándolo ([PLAN_IMPORTAR_MAPA.md](PLAN_IMPORTAR_MAPA.md)).
- Fuentes de modelos y texturas que sí valen: [RECURSOS_REUTILIZABLES.md](RECURSOS_REUTILIZABLES.md).

## 12. Enviar tu ciudad
- [ ] `validate mi_ciudad` acaba sin errores.
- [ ] He dado una vuelta a pie y en coche por toda la ciudad.
- [ ] `authors`, `license` y `provenance` dicen la verdad.
- [ ] Solo he tocado mi carpeta de `ciudades/`.
- [ ] Tengo Git LFS instalado (guarda los archivos grandes, como `.glb` y `.png`).

Con eso, abre un *pull request* (la propuesta de cambio de GitHub) con una o dos capturas. Firma los commits con `git commit -s`. Si necesitas algo que el juego no sabe hacer, abre un *issue* y cuéntalo antes: es un cambio del juego, no de tu ciudad.

## 13. Lo que todavía no se puede hacer
- Casas de `parcels/` puestas en una cuesta. Con modelos propios sí se puede (`rooms.toml`), si la acera es llana delante de la puerta.
- Cruces dentro de un puente: el tablero es una sola calle, de punta a punta. Tampoco dos puentes uno encima de otro.
- Romper una casa de `rooms.toml`, o que la gente de la calle entre en ella.
- Más de un distrito `grid` por ciudad.
- Avenidas con `[avenue]` (setos, pasos y rayado) de norte a sur; solo de oeste a este. Sin adornos, valen dos calles de un sentido (apartado 5).
- Señales de dirección prohibida. En una calle de un sentido solo hay flechas en el suelo.
- Encargos inventados: se elige dónde están los tres que hay.
- Cambiar la gente o la ropa por ciudad: son del juego. Los coches sí se pueden elegir ([COCHES.md](COCHES.md)).

**El proyecto trae diez ciudades:** `algaida`, `burgo_de_osma`, `ejemplo`, `manacor`, `montuiri`, `murcia`, `palma`, `sant_joan`, `santander` y `vilafranca_de_bonany`. Para empezar otra, copia `ejemplo`: es la más pequeña y está comentada.

## 14. `territorio/`: un municipio entero
Los distritos se dibujan uno a uno. Para un término municipal completo hay otro camino: un programa lee datos oficiales y escribe **teselas**, cuadrados de 256 × 256 m que el juego pone y quita según te mueves. Así están hechas Palma, Manacor, Algaida, Montuïri, Sant Joan y Vilafranca de Bonany. Los programas son los mismos para todas: [`tools/ciudades/municipio/LEEME.md`](../tools/ciudades/municipio/LEEME.md) explica cómo rehacer una o hacer otra.

| Fichero | Quién lo escribe | Qué lleva |
| :--- | :--- | :--- |
| `r_*.pal` | El programa | Suelo, casas, árboles, mobiliario, tapias y paseos |
| `a_*.zst`, `relief.toml` | El programa | Alturas del suelo; las de los distritos a mano, en `relief.toml` |
| `lejos.zst` | El programa | El relieve visto de lejos |
| `horizonte.zst` | El programa | La costa y las montañas que rodean el municipio. Puede faltar: entonces, alrededor solo hay mar |
| `viario.zst` | El programa | Calles y cruces para el tráfico |
| `puentes.zst`, `tuneles.toml` | El programa | Puentes y túneles; pueden faltar |
| `municipio.toml` | Tú | Lo que cambia al jugar con todo el municipio |

```toml
without = [[0, 0]]      # distritos que se quitan: su sitio lo ocupa lo de verdad
cars = 45               # coches alrededor de quien juega
people = 26             # y gente que pasea
pale_slabs = false      # las calles de piedra, de losas claras en hiladas rectas

[sea]                   # altura del agua, en metros
level = -0.2

[car]                   # dónde está el coche del principio
at = [258.0, 228.0]
towards = [258.0, 238.0]

[[exit]]                # una calle de un distrito que sigue en el territorio
district = [1, 0]
node = "avenida-oeste"

[[place]]               # un sitio en el minimapa
icon = "monumento"
at = [647.0, 1236.0]

[[landmark]]            # un edificio con dibujo propio, por su referencia catastral
name = "Catedral"       # los estilos, en `LandmarkStyle` (crates/city_proto/src/city.rs)
references = ["9800511DD6890B"]
style = "gothic"
storey = 4.3            # metros por planta, si no son los de siempre

[[boat]]                # un barco entre dos muelles: se coge con la E
name = "Cabrera"
outside = { at = [401.2, 0.0, 1497.1], towards = [420.0, 1470.0] }
inside = { at = [4824.0, 0.0, 14839.0], towards = [4809.0, 14822.0] }
```

- **Los distritos a mano mandan.** En su cuadrado no hay tesela, y sus calles se unen a las de fuera por los nudos de `[[exit]]`.
- **Sin nada dibujado a mano** también vale: un solo distrito `free`, con las listas de `streets/` vacías y `hidden = true`, encima de una tesela. Sirve para colocar ahí modelos, tiendas y encargos. Manacor es el ejemplo.
- **Se entra en las casas** que quedan cerca: el juego las construye al acercarse con el mismo generador que las de `parcels/`. Las que se rompen siguen rotas al volver y en la partida guardada. En las naves, las ruinas y las de más de 60 m de lado no se entra.
- **Sin municipio:** `OC_SIN_MUNICIPIO=1` abre solo los distritos a mano. Las mediciones (`OC_BENCH=1`) van siempre así, y en una ciudad sin ellos no miden nada útil.
- `validate` lee todas las teselas y dice cuáles están mal, si dos casas comparten sitio y si alguna calle de `[[exit]]` no sigue.
- Las teselas van en Git LFS.
