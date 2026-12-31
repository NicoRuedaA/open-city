# Añade coches al juego

Cada coche es **una carpeta** dentro de `coches/listos/`. La pones ahí, abres el juego y ya circula. No hay que apuntarlo en ningún sitio ni programar.

Para verlos, conducirlos y ajustarlos sin abrir el juego está **car-editor**: `coches/abrir.sh` ([cómo se usa](../coches/README.md)). Trabaja sobre esta misma carpeta, así que lo que guardas ahí es lo que sale en el juego.

## Índice
1. Instalar un coche ya hecho
2. La ficha: cómo es el coche
3. Los grupos: quién lleva cada coche
4. Coches de policía
5. Hacer un coche nuevo
6. Comprobarlo
7. Repartir coches
8. Pendiente

## 1. Instalar un coche ya hecho
1. Descomprime el zip en `coches/listos/`. Tiene que quedar `coches/listos/furgo_vieja/ficha.toml`, sin otra carpeta en medio.
2. Abre el juego.

Para quitarlo, borra su carpeta. Si no hay coches de alguna clase, salen los que trae el juego. Si una carpeta está mal, se salta y la consola dice por qué.

## 2. La ficha: cómo es el coche
`ficha.toml` dice cómo es el coche, **nunca quién lo lleva**. Así un coche nuevo sirve también para grupos que todavía no existen.

```toml
nombre = "Furgoneta vieja"       # sale en pantalla al conducirla
conduce_como = "todoterreno"
etiquetas = ["trabajo", "viejo"]
frecuencia = 2
colores = ["blanco", "gris"]
autor = "Ana"
licencia = "CC0-1.0"
procedencia = "Hecha por mí en Blender"
```

| Campo | Qué es | Si no se pone |
| :--- | :--- | :--- |
| `conduce_como` | `utilitario`, `berlina`, `todoterreno`, `deportivo` ([CONDUCCION.md](CONDUCCION.md)), `camion` o `patinete`. También decide a qué coches de la calle sustituye | Obligatorio |
| `etiquetas` | Palabras que lo describen. Puedes inventarte las que quieras | Ninguna |
| `frecuencia` | De 0 (no sale) a 10 (muy visto), comparado con los demás de su clase | 5 |
| `colores` | `blanco`, `azul`, `gris`, `negro`, `rojo`, `crema`, `antracita`, `verde`, `naranja`, uno propio como `"#1e90ff"`, o `propio` (la pintura del modelo, sin teñir) | Cualquiera de la calle |
| `punta_kmh` | Velocidad máxima, de 5 a 350 | La de su clase: 90 un camión, 25 un patinete |
| `licencia` | `CC0-1.0`, `CC-BY-4.0` o `privado` (hace falta permiso de su autor) | Obligatorio |
| `[conductor]` | Dónde va sentado quien conduce | No se ve a nadie dentro |
| `[montado]` | En un `patinete`, dónde van la cadera, los pies y las manos de quien lo lleva | Obligatorio en un `patinete` |

**Ajustes de conducción.** Si quieres que se conduzca distinto a los de su clase (más agarre, otra suspensión, más peso), cámbialo en car-editor, o a mano en `conduccion.toml`, en la misma carpeta. La lista está en [CONDUCCION.md](CONDUCCION.md#ajustes-de-cada-coche).

Etiquetas que conviene compartir para que los grupos se entiendan: `viejo`, `lujo`, `trabajo`, `rapido`, `familiar`.

**El conductor.** Medidas en metros desde el centro del coche, a 0,75 m del suelo: `x` a la derecha, `y` arriba y `z` negativa hacia el morro. Lo más fácil es copiar las de `coches/tools/fichas/` del coche que más se parezca y retocarlas.

**Camiones** (`camion`). Chocan con todo su largo y su alto, pesan una tonelada por metro y no llevan nitro. Si hay alguno, uno de cada diez vehículos de la calle es un camión.

**Patinetes y monorruedas** (`patinete`). Se va encima, y se inclinan en las curvas. Un golpe fuerte tira a quien lo lleva; si eres tú, te quita vida. No se abollan ni llevan nitro. Si hay alguno, uno de cada diez vehículos de la calle es de estos. Llevan `[montado]` en vez de `[conductor]`, con las mismas medidas:

```toml
conduce_como = "patinete"
punta_kmh = 25

[montado]
cadera = [0.0, 0.313, 0.086]
pies = [[-0.028, -0.607, -0.058], [0.028, -0.607, 0.109]]   # el izquierdo y el derecho
manos = [[-0.156, 0.351, -0.24], [0.156, 0.351, -0.24]]     # los puños; sin manillar, no se pone
sentado = false
```

Si los pies van uno delante del otro y no hay manillar, va de lado, como en una tabla.

## 3. Los grupos: quién lleva cada coche
`coches/listos/grupos.toml` es la lista. Un grupo se queda con los coches que llevan **todas** sus `etiquetas` y **ninguna** de `sin`:

```toml
[calle]                      # los que circulan

[policia]
etiquetas = ["policia"]

[repartidores]               # ejemplo de un grupo futuro
etiquetas = ["trabajo"]
sin = ["lujo"]
```

- **Cada ciudad puede cambiarlos** con un archivo `ciudades/<ciudad>/coches.toml` que tenga solo los grupos distintos. Por ejemplo, una ciudad sin deportivos: `[calle]` y debajo `sin = ["rapido"]`.
- **Tipos de personas.** Hoy el juego usa `calle` y los de policía. Cuando haya tipos de personas, cada uno dirá el nombre de su grupo: el ejecutivo, `lujo`; el repartidor, `repartidores`. Los coches no habrá que tocarlos.

## 4. Coches de policía
Lleva la etiqueta `policia`, y con eso el juego ya sabe que no circula como los demás y que enciende las luces. Una patrulla que solo lleve esa etiqueta sale con cualquier número de estrellas. Para reservarla, añade otra:

| Etiqueta | Estrellas | Pensada para |
| :--- | :--- | :--- |
| `normal` | 1 a 3 | Patrulla corriente |
| `alto` | 2 | Todoterreno ligero |
| `potente` | 3 y 4 | Persecución |
| `pesado` | 3 a 5, y controles desde 4 | Todoterreno que embiste |
| `rapido` | 4 y 5 | Deportivo |
| `rapido` y `especial` | 5 | Unidad especial |

Los de las colecciones llevan además su cuerpo, `nacional`, `guardia_civil` o `local`, y los locales, su municipio (`murcia`, `san_pedro`, `castilleja`, `aldaia`). Los grupos del juego los mezclan todos, con los locales muy de vez en cuando. Una ciudad que quiera solo los suyos lo dice en su `coches.toml`: por ejemplo, `sin = ["local"]` en sus grupos de policía.

La velocidad en una persecución depende de las estrellas, no del modelo.

## 5. Hacer un coche nuevo
Hace falta Blender y un modelo `.blend` o `.glb`:

- [ ] En **metros**, y dentro de lo que admite su clase, con retrovisores. La caja con la que choca y el sitio que ocupa en el tráfico salen de ahí solos.

| Clase | Largo | Ancho | Alto | Ruedas |
| :--- | :--- | :--- | :--- | :--- |
| Coches | 2,3 a 7,6 | 1,1 a 2,4 | 0,9 a 3 | 4 |
| `camion` | 4,5 a 12 | 1,8 a 3,3 | 1,8 a 4,2 | 4 a 12 |
| `patinete` | 0,2 a 3,7 | 0,2 a 1,7 | 0,2 a 2,2 | 1 a 4 |

Los que llevan `frecuencia = 0` no salen a la calle y pueden medir lo que sea.

- [ ] Mira hacia **−Y** (se le ve la cara en la vista frontal de Blender, tecla 1 del teclado numérico).
- [ ] Cada **rueda** es un objeto suelto, y su nombre empieza por `rueda` o `wheel`. Si las hay de dos modelos (las gemelas de un camión, la de atrás de un patinete), las otras empiezan por `rueda2`.
- [ ] El nombre de cada material dice qué es:

| Empieza por | Qué es |
| :--- | :--- |
| `pintura` | La chapa, lo que cambia de color. Obligatorio |
| `vidrio` | Lunas |
| `faro` | Faros: brillan de noche |
| `piloto` | Luces traseras |
| `calca` | Pegatinas y matrículas |
| Otro nombre | Lo demás |

- [ ] Si es de policía, dos objetos que empiecen por `sirena`, uno a cada lado.

Y se convierte:
```bash
blender -b --factory-startup --python-exit-code 1 --python coches/tools/convierte.py \
    -- --modelo mi_furgo.glb --nombre furgo_vieja
```
Crea `coches/listos/furgo_vieja/` con el modelo en tres niveles de detalle y una ficha para rellenar. Si algo falta, lo dice. Con `--escala 0.9` se ajusta el tamaño, y con `--ruedas 6` se dice cuántas lleva, si no son cuatro. Si tienes KTX-Software, pon delante `OC_KTX_BIN=<carpeta>/bin` y las texturas ocuparán menos en la gráfica.

### Las colecciones «Coches 3D»
Son ocho paquetes, España 2000 (24 coches), España 2010-2020 (30), Históricos (22), Lujo (20), Servicios (20), Ambulancias (14), Camiones y camionetas (46) y Patinetes y monorruedas (26), que no vienen como pide el juego: miran a otro lado, los materiales tienen otros nombres y cada uno trae medio millón de triángulos. Un guion los pasa todos, con su ficha y su conductor sentado:
```bash
OC_KTX_BIN=<carpeta>/bin python3 coches/tools/colecciones.py <carpeta descomprimida>
```
- `--solo seat_ibiza renault_clio` hace solo esos. Los que ya están no se tocan, salvo con `--rehacer`, que también rehace su ficha.
- Se quita lo que no se ve desde fuera ni por las lunas (motor, maletero). Quedan unos 70.000 triángulos de cerca y 9 o 10 MB por coche.
- Nombre, clase, etiquetas, frecuencia y colores están en la tabla `COCHES` del guion. Los históricos llevan las etiquetas `viejo` e `historico`: una ciudad que no los quiera pone `sin = ["historico"]`.
- **Los rotulados** (policía, carreteras) llevan sus letreros en una lámina aparte, `pintura`, y no se tiñen. Los demás dibujos pequeños caben en 15 casillas: si hay más, los menores se quedan en su color medio.
- **Las ambulancias** traen varios rótulos cada una y se usa uno, el que dice `COCHES`. Al aligerar, el dibujo se vuelve a proyectar sobre cada cara, para que las letras no se deformen. Circulan como un coche más: no acuden a emergencias.
- **Los camiones con remolque** (cinco) van sin él: el juego no sabe engancharlo.
- **A media distancia** (de 18 a 55 m) y **de lejos** (a más de 55 m) el guion quita lo que no se ve, compara la silueta con la de cerca y sube el detalle donde más falta. Los topes son `MEDIA` y `LEJOS`, en `convierte.py`. De lejos, las lunas son opacas.
- Para rehacer solo eso en los ya convertidos: `blender -b --factory-startup --python-exit-code 1 --python coches/tools/convierte.py -- --lejos coches/listos/seat_ibiza`. Se pueden poner varios.
- Si a un vehículo le faltan paneles, su carga ha gastado el presupuesto de triángulos: pon el material del panel en `ENTEROS`. Si es la rueda la que sale con cortes, dale más en `RUEDA_GRANDE`.
- A los que se pasan de tamaño menos de un 1,5 % se les encoge ese poco.
- Son de Cdevida, [@NecesitaTu](https://x.com/NecesitaTu) en X, y se publican con su permiso ([créditos](../coches/docs/CREDITOS.md)). La ficha de 198 aún dice `privado`. Lo que se convierta ahora sale como CC BY 4.0, la licencia con la que ya están publicadas.
- El mismo guion convierte los 419 de [Vehículos 3D de España](https://github.com/Cdevida/vehiculos-3D-espa-a) que no estaban en esas colecciones (CC BY 4.0). Están en la tabla `ESPANA` y en `coches/tools/espana.csv` y `espana_grandes.csv`. Las motos, las bicicletas y los quads se conducen como los patinetes, con sus ajustes en `conduccion.toml`.

## 6. Comprobarlo
```bash
cargo run -p city_tools -- validate coches --all
```
Dice qué le falta a cada coche, si se puede repartir y qué coches tiene cada grupo.

| Quiero… | Orden |
| :--- | :--- |
| Verlo y conducirlo ya, sin el juego | `coches/abrir.sh` |
| Verlo en el juego, conducido solo | `OC_DRIVE_DEMO=1 OC_DEMO_CAR=furgo_vieja cargo run --release -p city_app` (sale seguro, aunque sea raro) |
| Fotos y prueba de cada coche | `OC_PRUEBA=coches`: aparca cada uno, lo fotografía, se sube, lo conduce y se baja. Deja `logs/coche-*.png` y `logs/coches.txt`. Con `OC_HORA=23`, fotos de noche. `OC_PRUEBA_CASOS=seat_ibiza,nissan_skyline_r34` elige cuáles; si no, todos |
| Repetir el mismo reparto | `OC_SORTEO=7`: sin esto, cada vez que se abre el juego salen modelos distintos |
| Que toda la policía lleve el mío | `OC_POLICIA_MODELO=mi_patrulla` |
| Comparar con los del juego | `OC_SIN_MODELOS=1` |

No hay tope de modelos. De los de calle solo se cargan los que salen a circular, que se sortean al abrir el juego según su `frecuencia`: como en Palma hay 64 coches, da igual tener cien carpetas que mil. Las patrullas se cargan todas al empezar.

Cada coche choca como un rectángulo de su largo (menos 4 cm por punta) y del ancho de su chapa, sin retrovisores (`box_size`, en `coches/ficha/src/model.rs`). Los camiones chocan con toda su altura. En los demás es la misma para todos: a un furgón, las balas altas lo atraviesan.

## 7. Repartir coches
Los coches no se guardan en el repositorio: pesan mucho. Se reparten en un zip con la carpeta dentro.

- Solo con licencia `CC0-1.0` o `CC-BY-4.0`, y con `procedencia` rellena.
- **Nada sacado de otros juegos**, aunque esté retocado. Eso va como `privado` y se queda en tu ordenador.
- Sin logotipos ni nombres de marcas reales.

## 8. Pendiente
Está en la [hoja de ruta](06_HOJA_DE_RUTA.md#7-pendiente-vehículos): altura de los furgones, remolques, motos y grupos por tipo de persona.
