# Minijuegos

Cada minijuego tiene aquí su carpeta con lo que se puede cambiar sin programar.

| Carpeta | Qué es | Dónde se juega |
| :--- | :--- | :--- |
| `aura/` | Farmear aura: notas que caen al ritmo de la música | En el corro del chaval y Aqua Paws: acércate y pulsa **E** |

## Farmear aura

Pulsa **A S D F** (o las flechas) cuando cada nota llegue a su aro. Las notas largas se aguantan. Cuantas más aciertes seguidas, más aura da cada una, hasta el cuádruple. Ganas si acabas con más aura que tu rival.

### Añadir una canción

1. Copia `aura/seis_siete.toml` con otro nombre, por ejemplo `aura/mi_cancion.toml`.
2. Cambia el título, quién la ha hecho y las notas.
3. Compruébala: `cargo run -p city_tools -- validate minijuegos --all`. Si algo está mal, dice en qué compás.
4. Abre el juego: en el corro, izquierda y derecha cambian de canción.

No hace falta ningún archivo de sonido: **la música la toca el juego** con las notas que escribas.

### Cómo se escriben las notas

Hay una fila por tecla y el tiempo va de izquierda a derecha:

```
A |x.......|....x...|
S |..x.....|........|
D |....x...|........|
F |......x.|x===....|
```

| Signo | Qué es |
| :--- | :--- |
| `x` | Una nota |
| `=` | Alarga la nota de antes: hay que aguantar la tecla |
| `.` | Nada |
| `\|` | Separa los compases (cuatro golpes de música cada uno) |

- Cada compás se parte en 4, 8 o 16 casillas: cuantas más, más rápido se puede ir.
- Una línea en blanco empieza un bloque nuevo, que sigue donde acabó el anterior.
- Las filas sin notas se pueden quitar. Las de un mismo bloque tienen los mismos compases.
- Como mucho, dos notas a la vez.

### Lo demás del archivo

| Dato | Qué es |
| :--- | :--- |
| `bpm` | Velocidad: golpes de música por minuto, de 60 a 200 |
| `chords` | Los acordes, uno por compás, que se repiten: `do`, `re`, `mi`, `fa`, `sol`, `la`, `si`, con `#` y con `m` si es menor (`lam`) |
| `license` | `CC0-1.0` o `CC-BY-4.0`. Tiene que ser tuya: nada de copiar canciones conocidas |
| `provenance` | De dónde sale |

Y en cada nivel (`[[level]]`):

| Dato | Qué es |
| :--- | :--- |
| `name` | Su nombre |
| `rival` | `kid` (el chaval), `furry` (Aqua Paws) o `both` (los dos) |
| `rival_share` | Lo bueno que es el rival: 0.2 es flojo y 0.5 ya cuesta |
| `prize` | Dinero por ganar, hasta 1000 |
| `fall_s` | Segundos que tarda una nota en bajar: menos es más difícil |

## Hacer otro minijuego

Las reglas y los dibujos sí son código: `crates/city_app/src/minigames/`.
