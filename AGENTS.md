# Open City: guía para agentes

Juego de ciudad en mundo abierto, en Rust y Bevy. Qué es y qué hay en cada carpeta: [README.md](README.md). Aquí va solo lo que hace falta para trabajar en él.

## Skills

Son guías para una tarea concreta. **Antes de empezar, mira si la tuya está en la tabla y lee entero su `SKILL.md`.** Lo de `references/`, solo cuando la skill lo pida.

| Skill | Cuándo se usa |
| :--- | :--- |
| [edificio-real](skills/edificio-real/SKILL.md) | Copiar, medir o corregir un edificio, una plaza o un monumento que existe |

Para añadir otra: `skills/<nombre>/SKILL.md`, con `name` y `description` en la cabecera, y una fila en esta tabla. Corta, con órdenes que se puedan comprobar. Si la tarea ya está explicada en `docs/`, se enlaza; no se copia.

## Dónde mirar

| Para | Lee |
| :--- | :--- |
| Ciudades: calles, piezas, modelos, cuestas | [docs/CIUDADES.md](docs/CIUDADES.md) |
| Cómo se rehace una ciudad | `tools/ciudades/<ciudad>/LEEME.md` |
| Coches, canciones, periódicos | [docs/COCHES.md](docs/COCHES.md), [minijuegos/LEEME.md](minijuegos/LEEME.md), [prensa/LEEME.md](prensa/LEEME.md) |
| Personas, movimientos y gestos de «Personas 3D» | [docs/PERSONAS_3D.md](docs/PERSONAS_3D.md) |
| Moverse, armas, golpes, cámara, sensaciones y mira | [gameplay/README.md](gameplay/README.md) |
| Luz, materiales y rendimiento | [docs/ASPECTO.md](docs/ASPECTO.md) |
| Variables `OC_…` y pruebas dentro del juego | [docs/ENTORNO_DESARROLLO.md](docs/ENTORNO_DESARROLLO.md) |
| Qué se decidió y por qué | [docs/DECISIONES_FASE1.md](docs/DECISIONES_FASE1.md) |

## Cada mapa y su cuaderno

`docs/aprendizaje/` tiene un cuaderno por mapa: de dónde sale, qué se descartó, qué falló y cómo se arregló. **Antes de tocar un mapa, lee el suyo.**

| Mapa | Cuaderno | Sirve de ejemplo para |
| :--- | :--- | :--- |
| Palma | [palma.md](docs/aprendizaje/palma.md) | Hacer una ciudad desde cero |
| Manacor | [manacor.md](docs/aprendizaje/manacor.md) | Hacer un municipio entero con los programas que ya hay |
| Algaida | [algaida.md](docs/aprendizaje/algaida.md) | Hacer un pueblo, con varios monumentos modelados |
| Montuïri | [montuiri.md](docs/aprendizaje/montuiri.md) | Dar al campo su color, medir un edificio con fotos y corregir el relieve |
| Sant Joan | [sant_joan.md](docs/aprendizaje/sant_joan.md) | Hacer un pueblo con lo que ya hay, y casas grandes en cuesta |
| Vilafranca de Bonany | [vilafranca_de_bonany.md](docs/aprendizaje/vilafranca_de_bonany.md) | Hacer un edificio sin fotos y un polideportivo desde la foto aérea |
| Murcia | [murcia.md](docs/aprendizaje/murcia.md) | Traer una ciudad de otro juego |
| Santander | [santander.md](docs/aprendizaje/santander.md) | Traer una ciudad hecha de datos |
| El Burgo de Osma | [burgo_de_osma.md](docs/aprendizaje/burgo_de_osma.md) | Copiar un pueblo real casa a casa |

**Al terminar un cambio en un mapa, apunta en su cuaderno lo que hayas aprendido**, en el mismo commit:

- Apúntalo si le ahorra tiempo o un error a quien venga después: un fallo y su causa, algo descartado y por qué, una fuente que engaña, una medida que no cuadra.
- No lo apuntes si solo cuenta qué cambió: eso ya está en git. Las órdenes para rehacer el mapa van en `tools/ciudades/<ciudad>/LEEME.md`.
- Ponlo en el apartado que ya exista («Lo descartado», «Errores y solución», «Pendiente») y quita lo que haya dejado de ser verdad.
- Un mapa sin cuaderno estrena el suyo, con los apartados de `murcia.md`, y una fila en esta tabla.

## Normas

- **Una sola forma de hacer cada cosa.** Antes de añadir un sistema, busca el que ya lo hace y amplíalo.
- **El motor no nombra ninguna ciudad.** Lo propio de una va en `ciudades/<ciudad>/`; los programas que la fabrican, en `tools/ciudades/<ciudad>/`. Los de hacer un municipio entero son de todas: `tools/ciudades/municipio/`.
- **Lo que hace el protagonista va en `gameplay/`**, que no conoce la ciudad: ni policía, ni tráfico, ni misiones. Pruébalo antes en su campo de pruebas, `cargo gameplay`.
- **Todo modelo hecho por un programa se puede rehacer.** Cambia el programa, no solo su resultado.
- **Lo que entra tiene licencia y procedencia** en [docs/FUENTES_Y_LICENCIAS.md](docs/FUENTES_Y_LICENCIAS.md). Nada de marcas reales, de otros juegos ni de Google.
- **`CREDITS.md` se genera**: `cargo run -p city_tools -- credits`. Lo escrito a mano se pierde.
- **`coches/`, `npcs/` y `reconstructor/` tienen su propio repositorio**: todo cambio va también allí, en una PR (apartado siguiente).
- **La lista de vehículos, siempre al día**: si cambia algún coche de `coches/listos/`, `python3 coches/tools/lista.py` en el mismo commit.
- Modelos, imágenes y sonido van por Git LFS. No subas `generated/`, `.cache/` ni `reconstructor/data/`.
- Documentación en español, con frases cortas y sin jerga. Commits con el formato `feat(zona): …`, también en español.

## La gente: condiciones que no se negocian

El generador (`npcs/`) va por libre: se puede actualizar, volver a una versión anterior o dar más detalle a las personas **sin tocar ni compilar open-city**, que lee `assets/npcs` al arrancar. A cambio, lo que deje ahí cumple siempre esto:

- **Sitio**: `assets/npcs/<nombre>/` y una entrada en `manifiesto.json` con `id`, `trade`, `walk_speed`, `run_speed` y sus archivos. `sex`, `belly_m` y `uniform`, recomendados.
- **Quién está siempre**: `Protagonista`, `Chaval_67`, `Aqua_Paws` y `Vecino_21`, a quienes el juego llama por su nombre; al menos un policía, y un número de vecinos que no sea múltiplo de 11.
- **Uniforme**: `uniform` es el nombre del que lleva puesto (`guardia-civil`), en minúsculas y con guiones, y el mismo en todos los que vistan igual. `trade` dice qué hace; `uniform`, cómo va. **Los nombres los pone el generador, y open-city no guarda ninguna lista**: si una ciudad pide uno que nadie lleva, salen los policías de siempre y el comprobador avisa, sin dar error.
- **Tres modelos**, `lod0`, `lod1` y `lod2`: hasta 15.000, 5.000 y 2.500 triángulos.
- **Texturas** KTX2/BC7 en archivos aparte: hasta 12 MB por persona y 216 MB entre todas, sin contar la reserva (`"reserve": true`).
- **Esqueleto** de Rocketbox (`Bip01 …`, dedos incluidos), en metros y de pie.
- **Animaciones** en cada modelo: `idle_breathe`, `walk`, `run` y `crouch`, sin avanzar del sitio. `Chaval_67` y `Aqua_Paws`, además, los bailes.
- **Gestos de la cara**, si los hay: malla `cara`, con los 16 nombres de [PERSONAS_3D.md](docs/PERSONAS_3D.md) y en su orden.
- **Créditos** en `assets/npcs/CREDITS.md`.

Después de cambiar a alguien, `cargo run -p city_tools -- validate`; los bailes y los gestos los miran las pruebas. Si no cumple, se arregla la gente, no la condición. Una condición nueva se añade aquí y en el comprobador (`crates/city_tools/src/rocketbox.rs`).

## Módulos con repositorio propio

**Todo cambio en estas carpetas se manda como PR a su repositorio**, para que no se quede atrás. Sin esa PR, el cambio no está terminado.

| Carpeta | PR a | Dónde se hace el cambio |
| :--- | :--- | :--- |
| `coches/` | [NicoRuedaA/car-editor](https://github.com/NicoRuedaA/car-editor) | Aquí o allí, pero no en los dos a la vez |
| `npcs/` | [NicoRuedaA/npc-generator](https://github.com/NicoRuedaA/npc-generator) | Allí |
| `reconstructor/` | [rubmoyanop/city-reconstruction](https://github.com/rubmoyanop/city-reconstruction) | En [nuestra copia](https://github.com/NicoRuedaA/city-reconstruction) |

**Los módulos son independientes: van dentro de open-city, nunca al revés.** Ninguno usa ni copia nada del juego. Si los dos necesitan algo, como el humo, ese algo vive en el módulo y el juego lo usa desde ahí. `validate` lo comprueba con `coches/`.

Los repositorios van en la misma carpeta que open-city. `tools/sincronizar.sh` iguala las copias que hay en el ordenador, siempre con lo que está en `main`; ni sube nada ni abre la PR.

1. **Cambio hecho en el otro repositorio**: rama nueva, pruebas y PR. Cuando esté en su `main`, se sincroniza. En `reconstructor/` no hace falta esperar a su autor: basta con juntar la rama en el `main` de nuestra copia.
2. **Cambio hecho aquí, en `coches/`**: con el commit ya en `main`, se sincroniza. El script lo deja en el `main` local de car-editor; súbelo como rama y abre la PR:
   ```bash
   git -C ../car-editor push origin main:refs/heads/desde-open-city
   gh pr create -R NicoRuedaA/car-editor --base main --head desde-open-city
   ```
   Al integrarla, con *Create a merge commit*, no con *squash*: el script busca ese commit para saber por dónde iba.
3. Enlaza esa PR en la de open-city. No la integres sin permiso.

**No van a ningún otro sitio**, porque solo existen aquí: `reconstructor/LEEME.md`; `fabrica/`, `fabrica.sh`, `abrir.sh` y `.gitattributes` de `npcs/`; y `README.md` y `Cargo.toml` de `coches/`.

## Antes de dar algo por hecho

```bash
cargo test --workspace
cargo run -p city_tools -- validate    # o validate <ciudad>
```

- Si se ve en pantalla, míralo en el juego: las pruebas no ven una pared mal puesta. `tools/comparar/comparar.py` saca las mismas vistas de antes y después.
- Di qué has medido, qué has puesto a ojo y qué no has probado.
