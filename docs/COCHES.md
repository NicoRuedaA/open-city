# Añade coches al juego

Cada coche es **una carpeta** dentro de `assets/coches/`. La pones ahí, abres el juego y ya circula. No hay que apuntarlo en ningún sitio ni programar.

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
1. Descomprime el zip en `assets/coches/`. Tiene que quedar `assets/coches/furgo_vieja/ficha.toml`, sin otra carpeta en medio.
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
| `conduce_como` | `utilitario`, `berlina`, `todoterreno` o `deportivo` ([CONDUCCION.md](CONDUCCION.md)). También decide a qué coches de la calle sustituye | Obligatorio |
| `etiquetas` | Palabras que lo describen. Puedes inventarte las que quieras | Ninguna |
| `frecuencia` | De 0 (no sale) a 10 (muy visto), comparado con los demás de su clase | 5 |
| `colores` | `blanco`, `azul`, `gris`, `negro`, `rojo`, `crema`, `antracita`, `verde`, `naranja`, uno propio como `"#1e90ff"`, o `propio` (la pintura del modelo, sin teñir) | Cualquiera de la calle |
| `licencia` | `CC0-1.0`, `CC-BY-4.0` o `privado` (solo para tu ordenador) | Obligatorio |
| `[conductor]` | Dónde va sentado quien conduce | No se ve a nadie dentro |

Etiquetas que conviene compartir para que los grupos se entiendan: `viejo`, `lujo`, `trabajo`, `rapido`, `familiar`.

**El conductor.** Medidas en metros desde el centro del coche, a 0,75 m del suelo: `x` a la derecha, `y` arriba y `z` negativa hacia el morro. Lo más fácil es copiar las de `tools/coches/fichas/` del coche que más se parezca y retocarlas.

## 3. Los grupos: quién lleva cada coche
`assets/coches/grupos.toml` es la lista. Un grupo se queda con los coches que llevan **todas** sus `etiquetas` y **ninguna** de `sin`:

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

La velocidad en una persecución depende de las estrellas, no del modelo.

## 5. Hacer un coche nuevo
Hace falta Blender y un modelo `.blend` o `.glb`:

- [ ] En **metros**, de 3,4 a 5,2 de largo y de 1,4 a 2,4 de ancho.
- [ ] Mira hacia **−Y** (se le ve la cara en la vista frontal de Blender, tecla 1 del teclado numérico).
- [ ] Las **cuatro ruedas** son cuatro objetos sueltos, y su nombre empieza por `rueda` o `wheel`.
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
blender -b --factory-startup --python-exit-code 1 --python tools/coches/convierte.py \
    -- --modelo mi_furgo.glb --nombre furgo_vieja
```
Crea `assets/coches/furgo_vieja/` con el modelo en tres niveles de detalle y una ficha para rellenar. Si algo falta, lo dice. Con `--escala 0.9` se ajusta el tamaño. Si tienes KTX-Software, pon delante `OC_KTX_BIN=<carpeta>/bin` y las texturas ocuparán menos en la gráfica.

### Las colecciones «Coches 3D»
Son dos paquetes, España 2000 (24 coches) e Históricos (22), que no vienen como pide el juego: miran a otro lado, los materiales tienen otros nombres y cada uno trae medio millón de triángulos. Un guion los pasa todos, con su ficha y su conductor sentado:
```bash
OC_KTX_BIN=<carpeta>/bin python3 tools/coches/colecciones.py <carpeta descomprimida>
```
- `--solo seat_ibiza renault_clio` hace solo esos. Los que ya están no se tocan, salvo con `--rehacer`, que también rehace su ficha.
- Se quita lo que no se ve desde fuera ni por las lunas (motor, maletero). Quedan unos 70.000 triángulos de cerca y 9 o 10 MB por coche.
- Nombre, clase, etiquetas, frecuencia y colores están en la tabla `COCHES` del guion. Los históricos llevan las etiquetas `viejo` e `historico`: una ciudad que no los quiera pone `sin = ["historico"]`.
- **Se quedan fuera por tamaño:** SEAT 600 (3,30 × 1,38 m), Biscúter, triciclo Bonet y cuadriciclo Clément. Esperan a los coches de distinto tamaño (§8).
- Son marcas reales y no se sabe de dónde salen: licencia `privado`, solo para tu ordenador.

## 6. Comprobarlo
```bash
cargo run -p city_tools -- validate coches --all
```
Dice qué le falta a cada coche, si se puede repartir y qué coches tiene cada grupo.

| Quiero… | Orden |
| :--- | :--- |
| Verlo ya, conducido solo | `OC_DRIVE_DEMO=1 OC_DEMO_CAR=furgo_vieja cargo run --release -p city_app` (tiene que estar circulando) |
| Fotos y prueba de cada coche | `OC_PRUEBA=coches`: aparca cada uno, lo fotografía, se sube, lo conduce y se baja. Deja `logs/coche-*.png` y `logs/coches.txt`. Con `OC_HORA=23`, fotos de noche. `OC_PRUEBA_CASOS=seat_ibiza,skyline` elige cuáles |
| Repetir el mismo reparto | `OC_SORTEO=7`: sin esto, cada vez que se abre el juego salen modelos distintos |
| Que toda la policía lleve el mío | `OC_POLICIA_MODELO=mi_patrulla` |
| Comparar con los del juego | `OC_SIN_MODELOS=1` |

Se cargan a la vez como mucho 48 coches de calle y 12 patrullas, los de más `frecuencia`, para no llenar la memoria de la gráfica. Cuáles circulan se sortea al abrir el juego, según su `frecuencia`.

## 7. Repartir coches
Los coches no se guardan en el repositorio: pesan mucho. Se reparten en un zip con la carpeta dentro.

- Solo con licencia `CC0-1.0` o `CC-BY-4.0`, y con `procedencia` rellena.
- **Nada sacado de otros juegos**, aunque esté retocado. Eso va como `privado` y se queda en tu ordenador.
- Sin logotipos ni nombres de marcas reales.

## 8. Pendiente
Está en la [hoja de ruta](06_HOJA_DE_RUTA.md#7-pendiente-vehículos): coches de distinto tamaño, motos, camiones y grupos por tipo de persona.
