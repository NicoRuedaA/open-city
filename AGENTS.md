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
| Lo aprendido al traer cada ciudad | [docs/aprendizaje/](docs/aprendizaje) |
| Cómo se rehace una ciudad | `tools/ciudades/<ciudad>/LEEME.md` |
| Coches, canciones, periódicos | [docs/COCHES.md](docs/COCHES.md), [minijuegos/LEEME.md](minijuegos/LEEME.md), [prensa/LEEME.md](prensa/LEEME.md) |
| Luz, materiales y rendimiento | [docs/ASPECTO.md](docs/ASPECTO.md) |
| Variables `OC_…` y pruebas dentro del juego | [docs/ENTORNO_DESARROLLO.md](docs/ENTORNO_DESARROLLO.md) |
| Qué se decidió y por qué | [docs/DECISIONES_FASE1.md](docs/DECISIONES_FASE1.md) |

## Normas

- **Una sola forma de hacer cada cosa.** Antes de añadir un sistema, busca el que ya lo hace y amplíalo.
- **El motor no nombra ninguna ciudad.** Lo propio de una va en `ciudades/<ciudad>/`; los programas que la fabrican, en `tools/ciudades/<ciudad>/`.
- **Todo modelo hecho por un programa se puede rehacer.** Cambia el programa, no solo su resultado.
- **Lo que entra tiene licencia y procedencia** en [docs/FUENTES_Y_LICENCIAS.md](docs/FUENTES_Y_LICENCIAS.md). Nada de marcas reales, de otros juegos ni de Google.
- **`CREDITS.md` se genera**: `cargo run -p city_tools -- credits`. Lo escrito a mano se pierde.
- **`npcs/` y `reconstructor/` vienen de otros repositorios.** Se cambian allí y se traen con `tools/sincronizar.sh`; aquí solo se edita `reconstructor/LEEME.md`.
- Modelos, imágenes y sonido van por Git LFS. No subas `generated/`, `.cache/` ni `reconstructor/data/`.
- Documentación en español, con frases cortas y sin jerga. Commits con el formato `feat(zona): …`, también en español.

## Antes de dar algo por hecho

```bash
cargo test --workspace
cargo run -p city_tools -- validate    # o validate <ciudad>
```

- Si se ve en pantalla, míralo en el juego: las pruebas no ven una pared mal puesta. `tools/comparar/comparar.py` saca las mismas vistas de antes y después.
- Di qué has medido, qué has puesto a ojo y qué no has probado.
